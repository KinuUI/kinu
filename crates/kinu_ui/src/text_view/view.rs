use super::{TextViewAlignment,TextViewLink,TextViewNode,TextViewNodeKind,TextViewState};
use crate::{CodeBlock,CodeBlockState,Table,TableAppearance,TableColumn,TableRow};
use crate::input::{ReadOnlyTextLayout,ReadOnlyTextMapping,ReadOnlyTextRegion,ReadOnlyTextScope,TextGeometry,read_only_text_offset};
use crate::scroll_area::ScrollViewport;
use gpui::{prelude::*,App,ClipboardItem,Context,CursorStyle,Div,Edges,ElementContextScope,Entity,FontStyle,FontWeight,Global,Hsla,IntoElement,KeyBinding,MouseButton,Pixels,Point,Refineable,Render,RenderOnce,RichText,RichTextSpan,RichTextState,SharedString,StyleRefinement,TextStyleRefinement,UnderlineStyle,Window,canvas,div,fill,px,size};
#[cfg(feature="syntax")]
use gpui::Task;
use std::{collections::BTreeMap,ops::Range,rc::Rc,sync::Arc};

#[derive(Clone,PartialEq)]
pub struct TextViewTextAppearance {
    pub body:TextStyleRefinement,
    pub h1:TextStyleRefinement,
    pub h2:TextStyleRefinement,
    pub h3:TextStyleRefinement,
    pub h4:TextStyleRefinement,
    pub h5:TextStyleRefinement,
    pub h6:TextStyleRefinement,
    pub table_header:TextStyleRefinement,
    pub code:TextStyleRefinement,
    pub strong:TextStyleRefinement,
    pub link:TextStyleRefinement,
    pub inline_code_background:Option<Hsla>,
    pub inline_code_padding:Edges<f32>,
    pub inline_code_radius:Pixels,
}
impl Default for TextViewTextAppearance {
    fn default()->Self{Self{body:Default::default(),h1:heading_style(28.,FontWeight::BOLD),h2:heading_style(21.,FontWeight::SEMIBOLD),h3:heading_style(17.5,FontWeight::SEMIBOLD),
        h4:heading_style(15.75,FontWeight::SEMIBOLD),h5:heading_style(14.,FontWeight::SEMIBOLD),h6:heading_style(14.,FontWeight::MEDIUM),
        table_header:TextStyleRefinement{font_weight:Some(FontWeight::SEMIBOLD),font_variations:Some(Default::default()),..Default::default()},
        code:TextStyleRefinement{font_family:Some(if cfg!(target_os="macos"){"Menlo"}else if cfg!(target_os="windows"){"Consolas"}else{"DejaVu Sans Mono"}.into()),font_size:Some(px(13.).into()),..Default::default()},
        strong:TextStyleRefinement{font_weight:Some(FontWeight::BOLD),font_variations:Some(Default::default()),..Default::default()},
        link:TextStyleRefinement{underline:Some(UnderlineStyle{thickness:px(1.),..Default::default()}),..Default::default()},
        inline_code_background:None,inline_code_padding:Edges{top:0.1,right:0.25,bottom:0.1,left:0.25},inline_code_radius:px(3.)}}
}
fn heading_style(size:f32,weight:FontWeight)->TextStyleRefinement{
    TextStyleRefinement{font_size:Some(px(size).into()),line_height:Some(gpui::relative(1.4).into()),font_weight:Some(weight),font_variations:Some(Default::default()),..Default::default()}
}
#[derive(Clone)]
pub struct TextViewAppearance {
    pub text:TextViewTextAppearance,
    pub block_gap:Pixels,
    pub after_heading_gap:Pixels,
    pub heading_gap:Pixels,
    pub subheading_gap:Pixels,
    pub rule_gap:Pixels,
    pub list_indent:Pixels,
    pub nested_indent:Pixels,
    pub item_gap:Pixels,
    pub marker_gap:Pixels,
    pub task_size:Pixels,
    pub task_radius:Pixels,
    pub task_color:Option<Hsla>,
    pub quote:StyleRefinement,
    pub rule:StyleRefinement,
    pub image:StyleRefinement,
    pub table:TableAppearance,
    pub table_cell:StyleRefinement,
    pub table_first_cell:StyleRefinement,
    pub selection:Option<Hsla>,
}
impl Default for TextViewAppearance{
    fn default()->Self{
        Self{
            text:Default::default(),block_gap:px(16.),after_heading_gap:px(5.),heading_gap:px(16.),subheading_gap:px(16.),rule_gap:px(16.),
            list_indent:px(24.),nested_indent:px(24.),item_gap:px(4.),marker_gap:px(4.),task_size:px(16.),task_radius:px(4.),task_color:None,
            quote:StyleRefinement::default().border_l_3().pl(px(16.)),rule:StyleRefinement::default().h(px(2.)),image:StyleRefinement::default().rounded(px(4.)),
            table:TableAppearance{
                root:StyleRefinement::default().border_1().rounded(px(4.)),
                header:StyleRefinement::default().border_b_1(),row:StyleRefinement::default().border_b_1(),
                cell:StyleRefinement::default().px(px(8.)).py(px(6.)),header_cell:StyleRefinement::default().px(px(8.)).py(px(6.)),row_height:px(32.),..Default::default()
            },table_cell:Default::default(),table_first_cell:Default::default(),selection:None,
        }
    }
}
type CodeRenderer=Rc<dyn Fn(&Entity<CodeBlockState>,&TextViewNode,&mut Window,&mut App)->gpui::AnyElement>;
type NodeRenderer=Rc<dyn Fn(&TextViewNode,&mut Window,&mut App)->Option<gpui::AnyElement>>;
type TableFactory=Rc<dyn Fn(gpui::ElementId,Vec<TableColumn>,Vec<TableRow>,&mut Window,&mut App)->Table>;
type SeparatorRenderer=Rc<dyn Fn(gpui::ElementId,&mut Window,&mut App)->gpui::AnyElement>;
type TableRenderer=Rc<dyn Fn(Table,&TextViewNode,&mut Window,&mut App)->gpui::AnyElement>;
type LinkHandler=Rc<dyn Fn(&TextViewLink,&mut Window,&mut App)>;
#[derive(Clone,Default)]
struct Presentation {
    appearance:Rc<TextViewAppearance>,style:StyleRefinement,height:Option<Pixels>,
    code:Option<CodeRenderer>,table:Option<TableRenderer>,table_factory:Option<TableFactory>,separator:Option<SeparatorRenderer>,node:Option<NodeRenderer>,link:Option<LinkHandler>,
    task_marker:Option<Rc<dyn Fn(bool,&mut Window,&mut App)->gpui::AnyElement>>,
    task_control:Option<Rc<dyn Fn(gpui::ElementId,bool,&mut Window,&mut App)->gpui::AnyElement>>,
    scrollbar:Option<Rc<dyn Fn(gpui::Axis,&mut Window,&mut App)->crate::ScrollAreaScrollbar>>,
    fade:Option<crate::ScrollFade>,
}
fn same_callback<T:?Sized>(left:&Option<Rc<T>>,right:&Option<Rc<T>>)->bool{
    match(left,right){(None,None)=>true,(Some(left),Some(right))=>Rc::ptr_eq(left,right),_=>false}
}
impl PartialEq for Presentation{
    fn eq(&self,other:&Self)->bool{
        let left=&self.appearance;let right=&other.appearance;
        let table_equal=left.table.root==right.table.root&&left.table.header==right.table.header&&left.table.body==right.table.body&&left.table.row==right.table.row
            &&left.table.header_cell==right.table.header_cell&&left.table.cell==right.table.cell&&left.table.empty==right.table.empty&&left.table.row_height==right.table.row_height
            &&left.table.row_transition.is_none()&&right.table.row_transition.is_none();
        let appearance_equal=Rc::ptr_eq(left,right)||(table_equal&&left.text==right.text&&left.block_gap==right.block_gap&&left.after_heading_gap==right.after_heading_gap
            &&left.heading_gap==right.heading_gap&&left.subheading_gap==right.subheading_gap&&left.rule_gap==right.rule_gap&&left.list_indent==right.list_indent
            &&left.nested_indent==right.nested_indent&&left.item_gap==right.item_gap&&left.marker_gap==right.marker_gap&&left.task_size==right.task_size
            &&left.task_radius==right.task_radius&&left.task_color==right.task_color&&left.quote==right.quote&&left.rule==right.rule&&left.image==right.image&&left.table_cell==right.table_cell&&left.table_first_cell==right.table_first_cell&&left.selection==right.selection);
        appearance_equal&&self.style==other.style&&self.height==other.height&&self.fade==other.fade&&same_callback(&self.code,&other.code)&&same_callback(&self.table,&other.table)
            &&same_callback(&self.table_factory,&other.table_factory)&&same_callback(&self.separator,&other.separator)&&same_callback(&self.node,&other.node)&&same_callback(&self.link,&other.link)&&same_callback(&self.task_marker,&other.task_marker)&&same_callback(&self.task_control,&other.task_control)&&same_callback(&self.scrollbar,&other.scrollbar)
    }
}
/// Read-only formatted content with readable semantic defaults.
/// Parsing and selection stay in the native state; appearance remains replaceable.
#[derive(IntoElement)]
pub struct TextView {state:Entity<TextViewState>,config:Presentation}
impl TextView {
    pub fn new(state:&Entity<TextViewState>)->Self{Self{state:state.clone(),config:Default::default()}}
    pub fn appearance(mut self,appearance:TextViewAppearance)->Self{self.config.appearance=Rc::new(appearance);self}
    pub fn viewport_height(mut self,height:Pixels)->Self{assert!(height>px(0.),"TextView viewport height must be positive");self.config.height=Some(height);self}
    pub fn code_block(mut self,render:impl Fn(&Entity<CodeBlockState>,&TextViewNode,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.code=Some(Rc::new(render));self}
    pub fn table(mut self,render:impl Fn(Table,&TextViewNode,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.table=Some(Rc::new(render));self}
    /// Builds the document table using application-owned components while retaining native cells and selection.
    pub fn table_factory(mut self,render:impl Fn(gpui::ElementId,Vec<TableColumn>,Vec<TableRow>,&mut Window,&mut App)->Table+'static)->Self{self.config.table_factory=Some(Rc::new(render));self}
    pub fn separator(mut self,render:impl Fn(gpui::ElementId,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.separator=Some(Rc::new(render));self}
    pub fn render_node(mut self,render:impl Fn(&TextViewNode,&mut Window,&mut App)->Option<gpui::AnyElement>+'static)->Self{self.config.node=Some(Rc::new(render));self}
    pub fn on_link_click(mut self,handler:impl Fn(&TextViewLink,&mut Window,&mut App)+'static)->Self{self.config.link=Some(Rc::new(handler));self}
    pub fn task_marker(mut self,render:impl Fn(bool,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.task_marker=Some(Rc::new(render));self}
    /// Supplies a stable ID to a complete application-owned task control.
    pub fn task_control(mut self,render:impl Fn(gpui::ElementId,bool,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.task_control=Some(Rc::new(render));self}
    pub fn scrollbar(mut self,render:impl Fn(gpui::Axis,&mut Window,&mut App)->crate::ScrollAreaScrollbar+'static)->Self{self.config.scrollbar=Some(Rc::new(render));self}
    pub fn scroll_fade(mut self,fade:crate::ScrollFade)->Self{self.config.fade=Some(fade);self}
}
impl Styled for TextView{fn style(&mut self)->&mut StyleRefinement{&mut self.config.style}}
impl RenderOnce for TextView{fn render(self,_:&mut Window,_:&mut App)->impl IntoElement{ElementContextScope::new(self.config,self.state)}}

#[derive(Clone)]
struct InlineImage {index:usize,url:SharedString,alt:SharedString}
#[derive(Clone)]
struct InlinePlan {spans:Vec<RichTextSpan>,mapping:Arc<[ReadOnlyTextMapping]>,images:Vec<InlineImage>,links:Vec<InlineLink>}
#[derive(Clone)]
struct InlineLink {range:Range<usize>,hit:LinkHit}
#[derive(Clone,PartialEq)]
pub(super) struct LinkHit {id:usize,link:TextViewLink}
pub(super) struct LinkRegion {hit:LinkHit,bounds:gpui::Bounds<Pixels>}
pub(super) struct NodeCache {
    text:Option<(TextViewTextAppearance,gpui::TextStyle,Pixels,InlinePlan)>,rich:RichTextState,
    code:Option<Entity<CodeBlockState>>,
    errors:BTreeMap<RenderErrorPart,SharedString>,
    #[cfg(feature="syntax")] syntax:Option<Task<()>>,
}
#[derive(Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
enum RenderErrorPart{Syntax,Image(usize)}
pub(super) enum DragSelection{Word(Range<usize>),Block(Range<usize>)}
impl Default for NodeCache{fn default()->Self{Self{text:None,rich:Default::default(),code:None,errors:BTreeMap::new(),#[cfg(feature="syntax")]syntax:None}}}

#[derive(Clone,Debug,PartialEq,gpui::Action)]
#[action(no_json,no_register)]
struct Copy;
#[derive(Clone,Debug,PartialEq,gpui::Action)]
#[action(no_json,no_register)]
struct SelectAll;
struct Bindings;
impl Global for Bindings{}
pub(super) fn bind(cx:&mut App){
    if cx.has_global::<Bindings>(){return;}
    #[cfg(target_os="macos")]
    cx.bind_keys([KeyBinding::new("cmd-c",Copy,Some("KinuTextView")),KeyBinding::new("cmd-a",SelectAll,Some("KinuTextView"))]);
    #[cfg(not(target_os="macos"))]
    cx.bind_keys([KeyBinding::new("ctrl-c",Copy,Some("KinuTextView")),KeyBinding::new("ctrl-a",SelectAll,Some("KinuTextView"))]);
    cx.set_global(Bindings);
}
fn role_style(node:&TextViewNode,appearance:&TextViewTextAppearance)->TextStyleRefinement{
    let mut style=TextStyleRefinement::default();
    match node.kind{TextViewNodeKind::Heading(1)=>style.refine(&appearance.h1),TextViewNodeKind::Heading(2)=>style.refine(&appearance.h2),TextViewNodeKind::Heading(4)=>style.refine(&appearance.h4),TextViewNodeKind::Heading(5)=>style.refine(&appearance.h5),TextViewNodeKind::Heading(6)=>style.refine(&appearance.h6),TextViewNodeKind::Heading(_)=>style.refine(&appearance.h3),TextViewNodeKind::TableCell{header:true}=>style.refine(&appearance.table_header),_=>{}}
    style
}
fn inline_plan(node:&TextViewNode,appearance:&TextViewTextAppearance,inherited:&gpui::TextStyle,rem:Pixels)->InlinePlan{
    let mut plan=InlinePlan{spans:Vec::new(),mapping:Arc::from([]),images:Vec::new(),links:Vec::new()};let mut mapping=Vec::new();let mut offset=0;
    let style=role_style(node,appearance);
    let heading=matches!(node.kind,TextViewNodeKind::Heading(_)).then(||style.font_size.unwrap_or(inherited.font_size).to_pixels(rem));
    collect_inline(node,&style,appearance,heading,inherited,rem,&mut plan,&mut mapping,&mut offset);
    plan.mapping=mapping.into();plan
}
fn collect_inline(node:&TextViewNode,parent:&TextStyleRefinement,appearance:&TextViewTextAppearance,heading:Option<Pixels>,inherited:&gpui::TextStyle,rem:Pixels,plan:&mut InlinePlan,mapping:&mut Vec<ReadOnlyTextMapping>,offset:&mut usize){
    let link=if let TextViewNodeKind::Link(link)=&node.kind{Some((*offset,LinkHit{id:std::ptr::from_ref(node) as usize,link:link.clone()}))}else{None};
    let mut style=parent.clone();
    match &node.kind {
        TextViewNodeKind::Strong=>style.refine(&appearance.strong),
        TextViewNodeKind::Emphasis=>style.font_style=Some(FontStyle::Italic),
        TextViewNodeKind::Strikethrough=>style.strikethrough=Some(gpui::StrikethroughStyle{thickness:px(1.),..Default::default()}),
        TextViewNodeKind::Link(_)=>style.refine(&appearance.link),
        _=>{}
    }
    let mut span=match &node.kind{
        TextViewNodeKind::Text(text)|TextViewNodeKind::FootnoteReference(text)=>Some(RichTextSpan::new(text.to_string())),
        TextViewNodeKind::HardBreak=>Some(RichTextSpan::new("\n")),
        TextViewNodeKind::InlineCode(text)=>{
            style.refine(&appearance.code);
            if let Some(size)=heading{style.font_size=Some(px((f32::from(size)*0.875).round()).into());}
            let mut resolved=inherited.clone();resolved.refine(&style);
            let font_size=resolved.font_size.to_pixels(rem);
            let mut span=RichTextSpan::new(text.to_string());span.background=Some(appearance.inline_code_background.unwrap_or_else(||resolved.color.opacity(0.08)));span.radius=appearance.inline_code_radius;
            span.padding=appearance.inline_code_padding.map(|value|font_size * *value);Some(span)
        }
        TextViewNodeKind::Image{link,alt}=>{
            plan.images.push(InlineImage{index:plan.spans.len(),url:link.url.to_string().into(),alt:alt.to_string().into()});
            Some(RichTextSpan::inline(size(px(0.),px(0.)),px(0.)))
        }
        _=>None,
    };
    if let Some(mut span)=span.take(){
        span.style=style;let end=*offset+span.text.len();mapping.push(ReadOnlyTextMapping{local:*offset..end,document:node.text_range.clone()});*offset=end;plan.spans.push(span);
    }else{for child in node.children.iter(){collect_inline(child,&style,appearance,heading,inherited,rem,plan,mapping,offset);}}
    if let Some((start,hit))=link{plan.links.push(InlineLink{range:start..*offset,hit});}
}
fn measured_region(range:&Range<usize>,mapping:&Arc<[ReadOnlyTextMapping]>,rich:&RichTextState,window:&Window)->ReadOnlyTextRegion{
    let layout=rich.layout().expect("Inline text has been measured before prepaint completes");
    let bounds=rich.bounds().expect("Inline text has been prepainted before its wrapper");
    let geometry=TextGeometry{element:bounds,visual:window.element_to_window(bounds)};
    ReadOnlyTextRegion{range:range.clone(),layout:ReadOnlyTextLayout::Rich{layout,origin:bounds.origin},geometry,
        hit_bounds:geometry.visual.intersect(&window.content_mask().bounds),mapping:mapping.clone()}
}

impl TextViewState {
    fn link_at(&self,position:Point<Pixels>)->Option<LinkHit>{
        self.link_regions.borrow().iter().find(|region|region.bounds.contains(&position)).map(|region|region.hit.clone())
    }
    fn extend_selection(&mut self,position:Point<Pixels>,cx:&mut Context<Self>){
        self.drag_position=Some(position);
        if let Some(offset)=read_only_text_offset(&self.regions.borrow(),position){
            let offset=offset.min(self.selection.text.len());
            let next=match &self.drag_selection{
                Some(DragSelection::Word(origin))=>self.extend_selected_unit(origin,self.selection.word_range(offset)),
                Some(DragSelection::Block(origin))=>self.extend_selected_unit(origin,self.block_range(offset)),
                None=>self.selection.select_to(offset),
            };
            if next!=self.selection{self.selection=next;self.hovered_link=None;cx.notify();}
        }
    }
    fn block_range(&self,offset:usize)->Range<usize>{
        self.regions.borrow().iter().find(|region|region.range.contains(&offset)).map_or(offset..offset,|region|region.range.clone())
    }
    fn extend_selected_unit(&self,origin:&Range<usize>,target:Range<usize>)->crate::input::Buffer{
        if target.end<=origin.start{self.selection.move_to(origin.end).select_to(target.start)}
        else{self.selection.move_to(origin.start).select_to(origin.end.max(target.end))}
    }
    fn scroll_selection(&mut self,window:&mut Window,cx:&mut Context<Self>){
        if !self.selecting{self.drag_frame=None;return;}
        let Some((geometry,position))=self.viewport_geometry.zip(self.drag_position) else{return;};
        let Some(position)=geometry.to_element(position) else{return;};
        let distance=if position.y<geometry.element.top(){position.y-geometry.element.top()}else if position.y>geometry.element.bottom(){position.y-geometry.element.bottom()}else{px(0.)};
        let now=std::time::Instant::now();let elapsed=self.drag_frame.map_or(1./60.,|previous|now.duration_since(previous).as_secs_f32().min(0.05));self.drag_frame=Some(now);
        if distance!=px(0.){self.list.scroll_by(px((f32::from(distance)*12.).clamp(-1200.,1200.)*elapsed));window.request_animation_frame();cx.notify();}
    }
    fn inline_element(&mut self,node:&Arc<TextViewNode>,config:&Presentation,window:&mut Window,cx:&mut Context<Self>)->gpui::AnyElement{
        let key=Arc::as_ptr(node) as usize;
        let mut inherited=window.text_style();inherited.refine(&config.appearance.text.body);inherited.refine(&config.style.text);
        let rem=window.rem_size();
        let entry=self.cache.entry(key).or_default();
        if !entry.text.as_ref().is_some_and(|(style,parent,cached_rem,_)|style==&config.appearance.text&&parent==&inherited&&*cached_rem==rem){
            entry.text=Some((config.appearance.text.clone(),inherited.clone(),rem,inline_plan(node,&config.appearance.text,&inherited,rem)));
        }
        let mut plan=entry.text.as_ref().expect("Inline plan is initialized").3.clone();let rich=entry.rich.clone();
        if let Some(hit)=&self.hovered_link&&let Some(link)=plan.links.iter().find(|link|&link.hit==hit){
            for (span,mapping) in plan.spans.iter_mut().zip(plan.mapping.iter()){
                if mapping.local.start<link.range.end&&mapping.local.end>link.range.start{
                    let color=span.style.color.unwrap_or_else(||window.text_style().color);
                    if let Some(underline)=span.style.underline.as_mut(){underline.color=Some(color);}
                }
            }
        }
        let selected=self.selection.range();let selection_color=config.appearance.selection.unwrap_or_else(||window.text_style().color.opacity(0.25));
        let mut images=Vec::new();
        for image in &plan.images{
            let mut probe=gpui::img(image.url.clone()).object_fit(gpui::ObjectFit::Contain).into_any_element();
            let natural=probe.layout_as_root(gpui::AvailableSpace::min_size(),window,cx);
            let span=&mut plan.spans[image.index];
            let inline=span.inline_box.as_mut().expect("Image plan has an atomic inline span");
            inline.size=natural;inline.baseline=natural.height;inline.max_width=Some(gpui::relative(1.).into());
            let mut element=div().id(SharedString::from(format!("text-view-image-{key}-{}",image.index))).role(gpui::Role::Image).aria_label(image.alt.clone()).size_full().overflow_hidden()
                .child(gpui::img(image.url.clone()).size_full().object_fit(gpui::ObjectFit::Contain));
            let image_range=&plan.mapping[image.index].document;
            if selected.start<image_range.end&&selected.end>image_range.start{element=element.relative().child(div().absolute().top_0().left_0().size_full().bg(selection_color));}
            element.style().refine(&config.appearance.image);images.push((image.index,element));
            if let gpui::ImageSource::Resource(resource)=gpui::ImageSource::from(image.url.clone())
                &&let Some(Err(error))=window.get_asset::<gpui::ImgResourceLoader>(&resource,cx){
                self.cache.get_mut(&key).expect("Image cache entry").errors.insert(RenderErrorPart::Image(image.index),format!("Unable to load image {}: {error}",image.url).into());
            }else{
                self.cache.get_mut(&key).expect("Image cache entry").errors.remove(&RenderErrorPart::Image(image.index));
            }
        }
        let mut text=RichText::new(("text-view-inline",key),plan.spans).with_state(&rich);
        for (index,image) in images{text=text.inline_element(index,image);}
        let regions=self.regions.clone();let mapping=plan.mapping;let range=node.text_range.clone();
        let links=plan.links;let link_regions=self.link_regions.clone();
        let selection_region:Rc<std::cell::RefCell<Option<ReadOnlyTextRegion>>>=Rc::default();
        let paint_region=selection_region.clone();
        let background=canvas(|_,_,_|(),move|_,(),window,_|{
            if let Some(region)=paint_region.borrow().as_ref(){for bounds in region.selection_bounds(&selected){window.paint_quad(fill(bounds,selection_color));}}
        }).absolute().size_full();
        let mut wrapper=div().id(("text-view-text",key)).relative().flex().flex_col().w_full().min_w_0().child(background).child(text)
            .on_prepainted(move|_,window,_|{
                let region=measured_region(&range,&mapping,&rich,window);
                *selection_region.borrow_mut()=Some(region.clone());
                if region.hit_bounds.is_empty(){return;}
                for link in &links{for bounds in region.local_bounds(link.range.clone()){
                    if let Some(bounds)=region.geometry.to_window(bounds){let bounds=bounds.intersect(&region.hit_bounds);if !bounds.is_empty(){link_regions.borrow_mut().push(LinkRegion{hit:link.hit.clone(),bounds});}}
                }}
                let mut regions=regions.borrow_mut();if let Some(old)=regions.iter_mut().find(|old|old.range==range){*old=region;}else{regions.push(region);}
            });
        if let TextViewNodeKind::Heading(level)=node.kind{wrapper=wrapper.role(gpui::Role::Heading).aria_level(level as usize);}
        wrapper.into_any_element()
    }
    fn block_gap(previous:Option<&TextViewNode>,node:&TextViewNode,appearance:&TextViewAppearance)->Pixels{
        let Some(previous)=previous else{return px(0.);};
        match (&previous.kind,&node.kind){
            (TextViewNodeKind::Rule,_)|(_,TextViewNodeKind::Rule)=>appearance.rule_gap,
            (_,TextViewNodeKind::Heading(1|2))=>appearance.heading_gap,
            (_,TextViewNodeKind::Heading(_))=>appearance.subheading_gap,
            (TextViewNodeKind::Heading(_),_)=>appearance.after_heading_gap,
            _=>appearance.block_gap,
        }
    }
    fn children_element(&mut self,nodes:&[Arc<TextViewNode>],config:&Presentation,window:&mut Window,cx:&mut Context<Self>)->Div{
        let mut root=div().flex().flex_col().min_w_0().w_full();
        for (index,node) in nodes.iter().enumerate(){
            let gap=Self::block_gap(index.checked_sub(1).map(|index|nodes[index].as_ref()),node,&config.appearance);
            root=root.child(div().flex_none().min_w_0().mt(gap).child(self.node_element(node,config,window,cx)));
        }
        root
    }
    fn node_element(&mut self,node:&Arc<TextViewNode>,config:&Presentation,window:&mut Window,cx:&mut Context<Self>)->gpui::AnyElement{
        if let Some(render)=&config.node&&let Some(element)=render(node,window,cx){return element;}
        let key=Arc::as_ptr(node) as usize;
        match &node.kind{
            TextViewNodeKind::Document|TextViewNodeKind::Group=>self.children_element(&node.children,config,window,cx).into_any_element(),
            TextViewNodeKind::BlockQuote=>{
                let mut quote=self.children_element(&node.children,config,window,cx).border_color(window.text_style().color.opacity(0.2));quote.style().refine(&config.appearance.quote);quote.into_any_element()
            }
            TextViewNodeKind::List{start}=>{
                let mut body_style=window.text_style();body_style.refine(&config.appearance.text.body);
                let body_size=body_style.font_size.to_pixels(window.rem_size());
                let body_height=body_style.line_height.to_pixels(body_size.into(),window.rem_size());
                let mut list=div().id(("text-view-list",key)).role(gpui::Role::List).flex().flex_col().w_full().min_w_0();
                for (index,item) in node.children.iter().enumerate(){
                    let checked=match item.kind{TextViewNodeKind::ListItem{checked}=>checked,_=>None};
                    let marker=match checked{
                        Some(checked)=>{
                            let body=if let Some(render)=&config.task_control{render(("text-view-task-control",Arc::as_ptr(item) as usize).into(),checked,window,cx)}else if let Some(render)=&config.task_marker{render(checked,window,cx)}else{
                                div().size(config.appearance.task_size).flex().items_center().justify_center()
                                    .when(!checked,|marker|marker.border_1().rounded(config.appearance.task_radius))
                                    .when(checked,|marker|marker.child("✓")).into_any_element()
                            };
                            div().id(("text-view-task",Arc::as_ptr(item) as usize))
                                .when(config.task_control.is_none(),|marker|marker.role(gpui::Role::CheckBox).aria_toggled(gpui::Toggled::from(checked)).aria_disabled(true))
                                .flex_none().w(config.appearance.list_indent).h(body_height).flex().items_center().child(body).into_any_element()
                        }
                        None=>div().flex_none().w(config.appearance.list_indent).pr(config.appearance.marker_gap).text_align(gpui::TextAlign::Right)
                            .child(start.map_or_else(||"•".to_owned(),|start|format!("{}.",start as usize+index))).into_any_element(),
                    };
                    let mut content=div().flex_1().min_w_0().flex().flex_col();
                    for (child_index,child) in item.children.iter().enumerate(){
                        let nested=matches!(child.kind,TextViewNodeKind::List{..});
                        let mut block=div().min_w_0().mt(if child_index==0{px(0.)}else{config.appearance.item_gap});
                        if checked==Some(true)&&matches!(child.kind,TextViewNodeKind::Paragraph){block=block.line_through();}
                        let mut child_config=config.clone();
                        if nested{let mut appearance=(*config.appearance).clone();appearance.list_indent=appearance.nested_indent;child_config.appearance=Rc::new(appearance);}
                        content=content.child(block.child(self.node_element(child,&child_config,window,cx)));
                    }
                    list=list.child(div().id(("text-view-item",Arc::as_ptr(item) as usize)).role(gpui::Role::ListItem).flex().items_start().w_full()
                        .mt(if index==0{px(0.)}else{config.appearance.item_gap}).child(marker).child(content));
                }
                list.into_any_element()
            }
            TextViewNodeKind::Code{text,..}=>{
                let code=self.code_state(node,text,cx);
                let element=if let Some(render)=&config.code{render(&code,node,window,cx)}else{
                    let mut content=StyleRefinement::default().py(px(12.));content.text.refine(&config.appearance.text.code);
                    CodeBlock::new(&code).content_style(content).row_style(StyleRefinement::default().px(px(12.)))
                        .bg(window.text_style().color.opacity(0.06)).rounded(px(4.)).w_full().into_any_element()
                };
                ElementContextScope::new(ReadOnlyTextScope{focus:self.focus.clone(),selection:self.selection.range(),source_start:node.text_range.start,regions:self.regions.clone()},element).into_any_element()
            }
            TextViewNodeKind::Table{alignments}=>{
                let header=node.children.first().filter(|row|row.children.iter().any(|cell|matches!(cell.kind,TextViewNodeKind::TableCell{header:true})));
                let count=node.children.iter().map(|row|row.children.len()).max().unwrap_or(0);
                let mut columns=Vec::new();
                for index in 0..count{
                    let cell=header.and_then(|row|row.children.get(index)).map(|cell|self.aligned_cell(cell,index,alignments.get(index).copied(),config,window,cx));
                    columns.push(TableColumn::new(("text-view-column",index),cell.unwrap_or_else(||div().into_any_element())).flex(1.));
                }
                let mut rows=Vec::new();
                for (index,row) in node.children.iter().enumerate().skip(usize::from(header.is_some())){
                    let cells=(0..count).map(|column|row.children.get(column).map(|cell|self.aligned_cell(cell,column,alignments.get(column).copied(),config,window,cx)).unwrap_or_else(||div().into_any_element())).collect::<Vec<_>>();
                    rows.push(TableRow::new(("text-view-table-row",index),cells));
                }
                if let Some(factory)=&config.table_factory{
                    let table=factory(("text-view-table",key).into(),columns,rows,window,cx);
                    return if header.is_none(){table.without_header().into_any_element()}else{table.into_any_element()};
                }
                let mut appearance=config.appearance.table.clone();
                let border=window.text_style().color.opacity(0.2);
                let mut root_style=StyleRefinement::default().border_color(border);root_style.refine(&appearance.root);appearance.root=root_style;
                let mut header_style=StyleRefinement::default().border_color(border);header_style.refine(&appearance.header);appearance.header=header_style;
                let mut row_style=StyleRefinement::default().border_color(border);row_style.refine(&appearance.row);appearance.row=row_style;
                if header.is_none(){appearance.header.display=Some(gpui::Display::None);}
                let table=Table::new(("text-view-table",key)).columns(columns).rows(rows).appearance(appearance).w_full();
                if let Some(render)=&config.table{render(table,node,window,cx)}else{table.into_any_element()}
            }
            TextViewNodeKind::Rule=>{
                if let Some(render)=&config.separator{return render(("text-view-rule",key).into(),window,cx);}
                let mut rule=crate::Separator::new(("text-view-rule",key),gpui::Orientation::Horizontal,crate::SeparatorKind::Semantic)
                    .w_full().h(px(1.)).bg(window.text_style().color.opacity(0.2));
                rule.style().refine(&config.appearance.rule);rule.into_any_element()
            }
            TextViewNodeKind::FootnoteDefinition(id)=>div().flex().gap(config.appearance.marker_gap).child(id.to_string()).child(self.children_element(&node.children,config,window,cx)).into_any_element(),
            _=>self.inline_element(node,config,window,cx),
        }
    }
    fn aligned_cell(&mut self,node:&Arc<TextViewNode>,column:usize,alignment:Option<TextViewAlignment>,config:&Presentation,window:&mut Window,cx:&mut Context<Self>)->gpui::AnyElement{
        let mut cell=div().w_full().min_w_0().text_align(match alignment{Some(TextViewAlignment::Center)=>gpui::TextAlign::Center,Some(TextViewAlignment::End)=>gpui::TextAlign::Right,_=>gpui::TextAlign::Left});
        cell.style().refine(&config.appearance.table_cell);
        if column==0{cell.style().refine(&config.appearance.table_first_cell);}
        cell.child(self.inline_element(node,config,window,cx)).into_any_element()
    }
    fn code_state(&mut self,node:&Arc<TextViewNode>,text:&str,cx:&mut Context<Self>)->Entity<CodeBlockState>{
        let key=Arc::as_ptr(node) as usize;
        if let Some(code)=self.cache.get(&key).and_then(|cache|cache.code.as_ref()){return code.clone();}
        let code=cx.new(|cx|CodeBlockState::new(text.to_owned(),cx));
        self.cache.entry(key).or_default().code=Some(code.clone());
        #[cfg(feature="syntax")]
        if let Some(registry)=self.languages.clone()&&let TextViewNodeKind::Code{language:Some(language),..}=&node.kind&&let Ok(language)=registry.language(language){
            let text=text.to_owned();let revision=self.revision;let target=code.downgrade();
            let work=cx.background_executor().spawn(async move{
                crate::syntax::SyntaxSnapshot::parse_with_registry(&registry,language,crate::syntax::Rope::from_str(&text),revision,None,None,&std::sync::atomic::AtomicBool::new(false))
            });
            let task=cx.spawn(async move|owner,cx|{
                let result=work.await;
                match result{
                    Ok(snapshot)=>{if let Some(target)=target.upgrade(){let result=target.update(cx,|state,cx|state.set_syntax_snapshot(snapshot,cx));if let Err(error)=result{let _=owner.update(cx,|state,cx|{if let Some(cache)=state.cache.get_mut(&key){cache.errors.insert(RenderErrorPart::Syntax,error.into());cx.notify();}});}}}
                    Err(error)=>{let _=owner.update(cx,|state,cx|{if let Some(cache)=state.cache.get_mut(&key){cache.errors.insert(RenderErrorPart::Syntax,format!("Unable to highlight code: {error}").into());cx.notify();}});}
                }
            });
            self.cache.get_mut(&key).expect("Code cache entry").syntax=Some(task);
        }
        code
    }
}

impl Render for TextViewState {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement{
        let config=window.element_context::<Presentation>().cloned().expect("TextView presentation scope");
        if config.height.is_some(){self.scroll_selection(window,cx);}
        self.regions.borrow_mut().clear();
        self.link_regions.borrow_mut().clear();
        let mut scroll_controller=None;
        let content=match self.document.clone(){
            Err(error)=>div().id("text-view-parse-error").role(gpui::Role::Alert).child(error.to_string()).into_any_element(),
            Ok(document)=>{
                if let Some(height)=config.height{
                    let controller=ScrollViewport::for_list(("text-view-scroll",cx.entity_id()).into(),self.list.clone(),window,cx);
                    let owner=cx.entity().downgrade();let item_config=config.clone();
                    let list=gpui::list(self.list.clone(),move|index,window,cx|{
                        owner.upgrade().expect("A mounted TextView owns its list").update(cx,|state,cx|{
                            let node=&document.blocks()[index];
                            let gap=Self::block_gap(index.checked_sub(1).map(|index|document.blocks()[index].as_ref()),node,&item_config.appearance);
                            div().min_w_0().w_full().pt(gap).child(state.node_element(node,&item_config,window,cx)).into_any_element()
                        })
                    }).w_full().h_full();
                    let list=controller.bind_list(list);
                    let mut area=controller.clone().presentation(list);
                    if let Some(fade)=config.fade{area=area.scroll_fade(fade);}
                    if let Some(bar)=&config.scrollbar{area=area.scrollbar(bar(gpui::Axis::Vertical,window,cx));}
                    scroll_controller=Some(controller);
                    div().id("text-view-viewport").w_full().h(height).min_w_0().min_h_0().child(area).into_any_element()
                }else{self.children_element(document.blocks(),&config,window,cx).into_any_element()}
            }
        };
        let owner=cx.entity().downgrade();let moved=owner.clone();let released=owner.clone();let release_config=config.clone();
        let input=canvas(|_,_,_|(),move|_,(),window,_|{
            let moved=moved.clone();window.on_mouse_event(move|event:&gpui::MouseMoveEvent,phase,_,cx|{
                if !phase.capture(){return;}
                if let Some(owner)=moved.upgrade()&&owner.read(cx).selecting{
                    owner.update(cx,|state,cx|{if event.pressed_button==Some(MouseButton::Left){state.extend_selection(event.position,cx);}else{state.selecting=false;state.drag_position=None;}});cx.stop_propagation();
                }
            });
            let released=released.clone();let config=release_config.clone();window.on_mouse_event(move|event:&gpui::MouseUpEvent,phase,window,cx|{
                if !phase.capture()||event.button!=MouseButton::Left{return;}
                if let Some(owner)=released.upgrade()&&owner.read(cx).selecting{
                    owner.update(cx,|state,cx|{
                        state.extend_selection(event.position,cx);state.selecting=false;state.drag_selection=None;state.drag_position=None;state.drag_frame=None;
                        if let Some(link)=state.pressed_link.take()&&state.selection.range().is_empty()&&state.link_at(event.position).as_ref()==Some(&link){
                            if let Some(handler)=&config.link{handler(&link.link,window,cx);}else{cx.open_url(&link.link.url);}
                        }
                    });cx.stop_propagation();
                }
            });
        }).absolute().size_full();
        let mut document_content=div().id("text-view-input-owner").relative().w_full().min_w_0().child(content).child(input);
        if let Some(controller)=scroll_controller{document_content=controller.keyboard_element(document_content,&self.focus,window,cx);}
        let mut root=div().id("text-view-document").role(gpui::Role::Document).key_context("KinuTextView")
            .when(config.height.is_none(),|root|root.track_focus(&self.focus)).relative().min_w_0().w_full()
            .cursor(if self.hovered_link.is_some(){CursorStyle::PointingHand}else{CursorStyle::IBeam})
            .on_action(cx.listener(|state,_:&Copy,_,cx|{if state.selection.range().is_empty(){cx.propagate();}else{cx.write_to_clipboard(ClipboardItem::new_string(state.selected_text().to_owned()));}}))
            .on_action(cx.listener(|state,_:&SelectAll,_,cx|{state.selection=state.selection.move_to(0).select_to(state.selection.text.len());cx.notify();}))
            .on_mouse_down(MouseButton::Left,cx.listener(|state,event:&gpui::MouseDownEvent,window,cx|{
                if !state.regions.borrow().iter().any(|region|region.hit_bounds.contains(&event.position)){return;}
                let offset=read_only_text_offset(&state.regions.borrow(),event.position);let Some(offset)=offset else{return;};
                window.focus(&state.focus,cx);state.pressed_link=state.link_at(event.position);state.selecting=true;state.drag_position=Some(event.position);
                state.drag_selection = if event.modifiers.shift {
                    None
                } else {
                    match event.click_count {
                        2 => Some(DragSelection::Word(state.selection.word_range(offset))),
                        3.. => Some(DragSelection::Block(state.block_range(offset))),
                        _ => None,
                    }
                };
                if !event.modifiers.shift{state.selection=state.selection.move_to(offset);}
                state.extend_selection(event.position,cx);cx.notify();window.prevent_default();cx.stop_propagation();
            }))
            .on_mouse_move(cx.listener(|state,event:&gpui::MouseMoveEvent,_,cx|{let link=state.link_at(event.position);if state.hovered_link!=link{state.hovered_link=link;cx.notify();}}))
            .on_hover(cx.listener(|state,hovered:&bool,_,cx|{if !hovered&&state.hovered_link.take().is_some(){cx.notify();}}))
            .on_prepainted(move|bounds,window,cx|{if let Some(owner)=owner.upgrade(){owner.update(cx,|state,cx|{
                state.viewport_geometry=Some(TextGeometry{element:bounds,visual:window.element_to_window(bounds)});
                if state.list_height_hint.is_none() && let Some(row)=state.list.bounds_for_item(state.list.logical_scroll_top().item_ix) && row.size.height>px(0.){
                    state.list.clone().with_uniform_item_height(row.size.height);state.list_height_hint=Some(row.size.height);cx.notify();
                }
                if state.selecting&&let Some(position)=state.drag_position{state.extend_selection(position,cx);}
            });}})
            .child(document_content);
        root.text_style().refine(&config.appearance.text.body);root.style().refine(&config.style);
        for (key,cache) in &self.cache{for(part,error) in &cache.errors{
            let part=match part{RenderErrorPart::Syntax=>"syntax".to_owned(),RenderErrorPart::Image(index)=>format!("image-{index}")};
            root=root.child(div().id(SharedString::from(format!("text-view-render-error-{key}-{part}"))).role(gpui::Role::Alert).child(error.clone()));
        }}
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{draw,key};
    use gpui::{AppContext as _,TestAppContext,VisualTestContext};
    struct Host{state:Entity<TextViewState>,height:Option<Pixels>,links:Rc<std::cell::Cell<usize>>}
    fn appearance()->TextViewAppearance{
        let mut appearance=TextViewAppearance::default();
        appearance.text.body.font_size=Some(px(13.).into());appearance.text.body.line_height=Some(px(20.).into());
        appearance.text.h1.font_size=Some(px(28.).into());appearance.text.h1.line_height=Some(px(34.).into());
        appearance.text.code.font_size=Some(px(12.).into());appearance.text.inline_code_background=Some(gpui::rgb(0xdddddd).into());
        appearance.block_gap=px(12.);appearance.list_indent=px(24.);appearance.task_size=px(16.);appearance.table.row_height=px(28.);
        appearance
    }
    impl Render for Host{
        fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{
            let links=self.links.clone();
            div().w(px(400.)).h(px(600.)).child(TextView::new(&self.state).appearance(appearance()).on_link_click(move|_,_,_|links.set(links.get()+1)).when_some(self.height,|view,height|view.viewport_height(height)))
        }
    }
    fn document(view:&Entity<Host>,cx:&VisualTestContext)->Entity<TextViewState>{view.read_with(cx,|view,_|view.state.clone())}
    #[gpui::test]
    fn formatted_document_selects_across_table_and_code_with_one_owner(cx:&mut TestAppContext){
        let source="# Title\n\nHello **world** and `code`.\n\n| A | B |\n| - | - |\n| 日本 | cell |\n\n```rust\nlet x = 1;\n```\n\nLast paragraph.";
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown(source,cx)),height:None,links:Rc::default()});draw(cx);
        let state=document(&view,cx);
        assert!(state.read_with(cx,|state,_|state.regions.borrow().len())>=6);
        cx.update(|window,cx|window.focus(&state.read(cx).focus.clone(),cx));draw(cx);
        key(cx,if cfg!(target_os="macos"){"cmd-a"}else{"ctrl-a"});draw(cx);
        key(cx,if cfg!(target_os="macos"){"cmd-c"}else{"ctrl-c"});
        let expected=state.read_with(cx,|state,_|state.document().unwrap().text().to_string());
        cx.update(|_,cx|assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(),Some(expected.as_str())));
        assert!(expected.contains("Hello world and code."));assert!(expected.contains("日本\tcell"));assert!(expected.contains("let x = 1;"));
        state.read_with(cx,|state,cx|{for code in state.cache.values().filter_map(|entry|entry.code.as_ref()){assert!(code.read(cx).selection().is_empty(),"The document owns selection across code");}});
    }
    #[gpui::test]
    fn streaming_keeps_block_layout_identity_and_unchanged_updates_do_not_parse(cx:&mut TestAppContext){
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown("# Stable\n\nhello",cx)),height:None,links:Rc::default()});draw(cx);
        let state=document(&view,cx);
        let (node,layout,revision)=state.read_with(cx,|state,_|{let node=state.document().unwrap().blocks()[0].clone();let layout=state.cache[&(Arc::as_ptr(&node) as usize)].rich.layout().unwrap();(node,layout,state.revision)});
        state.update(cx,|state,cx|state.set_text("# Stable\n\nhello",cx));assert_eq!(state.read_with(cx,|state,_|state.revision),revision);
        state.update(cx,|state,cx|state.push_str(" world",cx));draw(cx);
        state.read_with(cx,|state,_|{
            assert!(Arc::ptr_eq(&node,&state.document().unwrap().blocks()[0]));
            assert!(Arc::ptr_eq(&layout,&state.cache[&(Arc::as_ptr(&node) as usize)].rich.layout().unwrap()));
            assert!(state.document().unwrap().text().contains("hello world"));
        });
    }
    #[gpui::test]
    fn long_documents_render_only_the_visible_blocks_and_reach_the_end(cx:&mut TestAppContext){
        let source=(0..10_000).map(|index|format!("Paragraph {index}\n\n")).collect::<String>();
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown(source,cx)),height:Some(px(180.)),links:Rc::default()});
        let state=document(&view,cx);cx.run_until_parked();draw(cx);cx.run_until_parked();draw(cx);
        assert!(!state.read_with(cx,|state,_|state.parsing()));
        assert_eq!(state.read_with(cx,|state,_|state.document().unwrap().blocks().len()),10_000);
        assert!(state.read_with(cx,|state,_|state.cache.len())<50);
        assert!(state.read_with(cx,|state,_|state.list.max_offset_for_scrollbar().y)>px(100_000.),"The scrollbar must include unmeasured blocks using a measured height hint");
        state.update(cx,|state,cx|{state.list.scroll_to_end();cx.notify();});draw(cx);
        assert!(state.read_with(cx,|state,_|state.list.logical_scroll_top().item_ix)>9900);
        assert!(state.read_with(cx,|state,_|state.regions.borrow().iter().any(|region|region.range.end>state.selection.text.len()-100)));
    }
    #[gpui::test]
    fn links_activate_only_inside_their_measured_text(cx:&mut TestAppContext){
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown("[first](https://example.com) then [second](https://example.com)",cx)),height:None,links:Rc::default()});draw(cx);
        let state=document(&view,cx);
        let position=|range:Range<usize>,cx:&VisualTestContext|state.read_with(cx,|state,_|{
            let regions=state.regions.borrow();let region=&regions[0];let bounds=region.selection_bounds(&range)[0];region.geometry.to_window(bounds).unwrap().center()
        });
        cx.simulate_click(position(0..5,cx),gpui::Modifiers::default());draw(cx);
        assert_eq!(view.read_with(cx,|view,_|view.links.get()),1);
        cx.simulate_click(position(5..11,cx),gpui::Modifiers::default());draw(cx);
        assert_eq!(view.read_with(cx,|view,_|view.links.get()),1,"Whitespace between links is not a link");
        cx.simulate_click(position(11..17,cx),gpui::Modifiers::default());draw(cx);
        assert_eq!(view.read_with(cx,|view,_|view.links.get()),2);
    }
    #[gpui::test]
    fn composed_parts_keep_native_cells_selection_and_single_task_semantics(cx:&mut TestAppContext){
        struct ComposedHost { state:Entity<TextViewState>, calls:Rc<std::cell::Cell<[usize;3]>> }
        impl Render for ComposedHost {
            fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement{
                let table_calls=self.calls.clone();let rule_calls=self.calls.clone();let task_calls=self.calls.clone();
                TextView::new(&self.state)
                    .table_factory(move |id,columns,rows,_,_|{
                        let mut calls=table_calls.get();calls[0]+=1;table_calls.set(calls);
                        assert_eq!(columns.len(),2);assert_eq!(rows.len(),1);
                        Table::new(id).columns(columns).rows(rows)
                    })
                    .separator(move |id,_,_|{
                        let mut calls=rule_calls.get();calls[1]+=1;rule_calls.set(calls);
                        crate::Separator::new(id,gpui::Orientation::Horizontal,crate::SeparatorKind::Semantic).into_any_element()
                    })
                    .task_control(move |id,checked,_,_|{
                        let mut calls=task_calls.get();calls[2]+=1;task_calls.set(calls);
                        crate::Checkbox::new(id,if checked{crate::CheckState::Checked}else{crate::CheckState::Unchecked}).disabled(true).into_any_element()
                    })
            }
        }
        let (view,cx)=cx.add_window_view(|_,cx|ComposedHost{state:cx.new(|cx|TextViewState::markdown("- [x] Ready\n\n| A | B |\n| - | - |\n| 日本 | Rust |\n\n---",cx)),calls:Rc::default()});draw(cx);
        let state=view.read_with(cx,|host,_|host.state.clone());
        assert!(view.read_with(cx,|host,_|host.calls.get().iter().all(|count|*count>0)));
        cx.update(|window,cx|window.focus(&state.read(cx).focus.clone(),cx));draw(cx);
        key(cx,if cfg!(target_os="macos"){"cmd-a"}else{"ctrl-a"});
        assert!(state.read_with(cx,|state,_|state.selected_text().contains("日本\tRust")));
    }
    #[gpui::test]
    fn double_click_selects_a_word_and_triple_click_selects_a_paragraph(cx:&mut TestAppContext){
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown("Hello **world** again.\n\nNext paragraph.",cx)),height:None,links:Rc::default()});draw(cx);
        let state=document(&view,cx);
        let position=state.read_with(cx,|state,_|{let regions=state.regions.borrow();let region=&regions[0];region.geometry.to_window(region.selection_bounds(&(6..11))[0]).unwrap().center()});
        for (count,expected) in [(2,"world"),(3,"Hello world again.")]{
            cx.simulate_event(gpui::MouseDownEvent{position,button:MouseButton::Left,click_count:count,..Default::default()});draw(cx);
            cx.simulate_event(gpui::MouseUpEvent{position,button:MouseButton::Left,click_count:count,..Default::default()});draw(cx);
            assert_eq!(state.read_with(cx,|state,_|state.selected_text().to_owned()),expected);
        }
    }
    #[gpui::test]
    fn bounded_document_keeps_copy_and_native_scroll_key_contexts(cx:&mut TestAppContext){
        let source=(0..20).map(|index|format!("Paragraph {index}\n\n")).collect::<String>();
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown(source,cx)),height:Some(px(180.)),links:Rc::default()});draw(cx);
        let state=document(&view,cx);cx.update(|window,cx|window.focus(&state.read(cx).focus.clone(),cx));draw(cx);
        key(cx,if cfg!(target_os="macos"){"cmd-a"}else{"ctrl-a"});
        assert_eq!(state.read_with(cx,|state,_|state.selected_text().to_string()),state.read_with(cx,|state,_|state.document().unwrap().text().to_string()));
        key(cx,if cfg!(target_os="macos"){"cmd-c"}else{"ctrl-c"});
        cx.update(|_,cx|assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(),Some(state.read(cx).document().unwrap().text().as_ref())));
        key(cx,"end");draw(cx);
        assert!(state.read_with(cx,|state,_|state.list.logical_scroll_top().item_ix)>10,"End must retain the shared Scroll Area keyboard behavior");
        assert!(state.read_with(cx,|state,_|state.regions.borrow().iter().any(|region|region.range.end>=state.selection.text.trim_end().len())),"End must reveal the final paragraph despite estimated offscreen heights");
    }
}
