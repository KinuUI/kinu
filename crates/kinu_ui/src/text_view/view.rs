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
    pub list_marker:TextStyleRefinement,
    /// Additional typography for unordered markers; ordered markers retain list_marker.
    pub bullet_marker:Option<TextStyleRefinement>,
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
        list_marker:TextStyleRefinement::default(),bullet_marker:None,
        table_header:TextStyleRefinement{font_weight:Some(FontWeight::SEMIBOLD),font_variations:Some(Default::default()),..Default::default()},
        code:TextStyleRefinement{font_family:Some(if cfg!(target_os="macos"){"Menlo"}else if cfg!(target_os="windows"){"Consolas"}else{"DejaVu Sans Mono"}.into()),font_size:Some(px(13.).into()),..Default::default()},
        strong:TextStyleRefinement{font_weight:Some(FontWeight::BOLD),font_variations:Some(Default::default()),..Default::default()},
        link:TextStyleRefinement{underline:Some(UnderlineStyle{thickness:px(1.),..Default::default()}),..Default::default()},
        inline_code_background:None,inline_code_padding:Edges{top:0.1,right:0.25,bottom:0.1,left:0.25},inline_code_radius:px(3.)}}
}
fn heading_style(size:f32,weight:FontWeight)->TextStyleRefinement{
    TextStyleRefinement{font_size:Some(px(size).into()),line_height:Some(gpui::relative(1.4).into()),font_weight:Some(weight),font_variations:Some(Default::default()),..Default::default()}
}
/// Presentation of list depth; Markdown source markers remain unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListMarkerStyle {
    #[default]
    Uniform,
    Hierarchical,
}
fn list_marker(start: Option<u32>, index: usize, depth: usize, style: ListMarkerStyle) -> String {
    let level = match style { ListMarkerStyle::Uniform => 0, ListMarkerStyle::Hierarchical => depth % 3 };
    let Some(start) = start else { return ["•", "◦", "▪"][level].to_owned(); };
    let number = u64::from(start) + index as u64;
    let marker = match level {
        1 if number > 0 => {
            let mut number = number;
            let mut letters = Vec::new();
            while number > 0 { number -= 1; letters.push((b'a' + (number % 26) as u8) as char); number /= 26; }
            letters.iter().rev().collect::<String>()
        }
        2 if (1..=3999).contains(&number) => {
            let mut number = number;
            let mut roman = String::new();
            for (value, glyph) in [(1000,"m"),(900,"cm"),(500,"d"),(400,"cd"),(100,"c"),(90,"xc"),(50,"l"),(40,"xl"),(10,"x"),(9,"ix"),(5,"v"),(4,"iv"),(1,"i")] {
                while number >= value { roman.push_str(glyph); number -= value; }
            }
            roman
        }
        _ => number.to_string(),
    };
    format!("{marker}.")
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
    pub list_marker_style: ListMarkerStyle,
    pub item_gap:Pixels,
    pub marker_gap:Pixels,
    pub task_size:Pixels,
    pub task_gap:Pixels,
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
            list_indent:px(24.),nested_indent:px(24.),list_marker_style:ListMarkerStyle::Uniform,item_gap:px(4.),marker_gap:px(4.),task_size:px(16.),task_gap:px(8.),task_radius:px(4.),task_color:None,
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
pub type TaskToggle = Rc<dyn Fn(bool,&mut Window,&mut App)>;
type TaskHandler = Rc<dyn Fn(&TextViewNode,bool,&mut Window,&mut App)>;
type EditableTaskRenderer = Rc<dyn Fn(gpui::ElementId,bool,TaskToggle,&mut Window,&mut App)->gpui::AnyElement>;
type LinkHandler=Rc<dyn Fn(&TextViewLink,&mut Window,&mut App)>;
#[derive(Clone,Default)]
struct Presentation {
    appearance:Rc<TextViewAppearance>,style:StyleRefinement,body_style:Option<StyleRefinement>,height:Option<Pixels>,
    code:Option<CodeRenderer>,table:Option<TableRenderer>,table_factory:Option<TableFactory>,separator:Option<SeparatorRenderer>,node:Option<NodeRenderer>,link:Option<LinkHandler>,
    task_handler:Option<TaskHandler>,editable_task:Option<EditableTaskRenderer>,
    task_marker:Option<Rc<dyn Fn(bool,&mut Window,&mut App)->gpui::AnyElement>>,
    bullet_marker:Option<Rc<dyn Fn(usize,Hsla,&mut Window,&mut App)->gpui::AnyElement>>,
    task_control:Option<Rc<dyn Fn(gpui::ElementId,bool,&mut Window,&mut App)->gpui::AnyElement>>,
    scrollbar:Option<Rc<dyn Fn(gpui::Axis,&mut Window,&mut App)->crate::ScrollAreaScrollbar>>,
    fade:Option<crate::ScrollFade>,
    host:Option<crate::document_host::DocumentHost>,
    list_depth: usize,
    item_fragment:Option<Range<usize>>,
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
            &&left.list_marker_style==right.list_marker_style&&left.nested_indent==right.nested_indent&&left.item_gap==right.item_gap&&left.marker_gap==right.marker_gap&&left.task_gap==right.task_gap&&left.task_size==right.task_size
            &&left.task_radius==right.task_radius&&left.task_color==right.task_color&&left.quote==right.quote&&left.rule==right.rule&&left.image==right.image&&left.table_cell==right.table_cell&&left.table_first_cell==right.table_first_cell&&left.selection==right.selection);
        same_callback(&self.task_handler,&other.task_handler)&&same_callback(&self.editable_task,&other.editable_task)&&same_callback(&self.bullet_marker,&other.bullet_marker)&&self.host==other.host&&appearance_equal&&self.style==other.style&&self.body_style==other.body_style&&self.height==other.height&&self.fade==other.fade&&same_callback(&self.code,&other.code)&&same_callback(&self.table,&other.table)
            &&same_callback(&self.table_factory,&other.table_factory)&&same_callback(&self.separator,&other.separator)&&same_callback(&self.node,&other.node)&&same_callback(&self.link,&other.link)&&same_callback(&self.task_marker,&other.task_marker)&&same_callback(&self.task_control,&other.task_control)&&same_callback(&self.scrollbar,&other.scrollbar)
    }
}
/// Read-only formatted content with readable semantic defaults.
/// Parsing and selection stay in the native state; appearance remains replaceable.
#[derive(IntoElement)]
pub struct TextView {state:Entity<TextViewState>,config:Presentation}
impl TextView {
    pub fn new(state:&Entity<TextViewState>)->Self{Self{state:state.clone(),config:Default::default()}}
    /// Delegates editable selection and native input ownership to a document host.
    pub fn document_host(mut self,host:crate::document_host::DocumentHost)->Self{self.config.host=Some(host);self}
    pub fn appearance(mut self,appearance:TextViewAppearance)->Self{self.config.appearance=Rc::new(appearance);self}
    pub fn viewport_height(mut self,height:Pixels)->Self{assert!(height>px(0.),"TextView viewport height must be positive");self.config.height=Some(height);self}
    /// Styles the document body independently of the full-width scroll viewport.
    /// Width, horizontal margins and horizontal padding apply to every virtual row;
    /// top and bottom padding apply once at the document edges.
    pub fn body_style(mut self,style:StyleRefinement)->Self{self.config.body_style=Some(style);self}
    pub fn code_block(mut self,render:impl Fn(&Entity<CodeBlockState>,&TextViewNode,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.code=Some(Rc::new(render));self}
    pub fn table(mut self,render:impl Fn(Table,&TextViewNode,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.table=Some(Rc::new(render));self}
    /// Builds the document table using application-owned components while retaining native cells and selection.
    pub fn table_factory(mut self,render:impl Fn(gpui::ElementId,Vec<TableColumn>,Vec<TableRow>,&mut Window,&mut App)->Table+'static)->Self{self.config.table_factory=Some(Rc::new(render));self}
    pub fn separator(mut self,render:impl Fn(gpui::ElementId,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.separator=Some(Rc::new(render));self}
    pub fn render_node(mut self,render:impl Fn(&TextViewNode,&mut Window,&mut App)->Option<gpui::AnyElement>+'static)->Self{self.config.node=Some(Rc::new(render));self}
    pub fn on_link_click(mut self,handler:impl Fn(&TextViewLink,&mut Window,&mut App)+'static)->Self{self.config.link=Some(Rc::new(handler));self}
    /// Composes unordered markers from nesting depth and resolved foreground while retaining native list geometry.
    pub fn bullet_marker(mut self,render:impl Fn(usize,Hsla,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.bullet_marker=Some(Rc::new(render));self}
    pub fn task_marker(mut self,render:impl Fn(bool,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.task_marker=Some(Rc::new(render));self}
    /// Supplies a stable ID to a complete application-owned task control.
    pub fn task_control(mut self,render:impl Fn(gpui::ElementId,bool,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.task_control=Some(Rc::new(render));self}
    pub fn on_task_toggle(mut self,handler:impl Fn(&TextViewNode,bool,&mut Window,&mut App)+'static)->Self{self.config.task_handler=Some(Rc::new(handler));self}
    pub fn editable_task_control(mut self,render:impl Fn(gpui::ElementId,bool,TaskToggle,&mut Window,&mut App)->gpui::AnyElement+'static)->Self{self.config.editable_task=Some(Rc::new(render));self}
    pub fn scrollbar(mut self,render:impl Fn(gpui::Axis,&mut Window,&mut App)->crate::ScrollAreaScrollbar+'static)->Self{self.config.scrollbar=Some(Rc::new(render));self}
    pub fn scroll_fade(mut self,fade:crate::ScrollFade)->Self{self.config.fade=Some(fade);self}
}
impl Styled for TextView{fn style(&mut self)->&mut StyleRefinement{&mut self.config.style}}
impl RenderOnce for TextView{fn render(self,_:&mut Window,_:&mut App)->impl IntoElement{ElementContextScope::new(self.config,self.state)}}

/// Scrolling fragments retain source identities independently of their visual rows.
#[derive(Clone)]
pub(super) struct DocumentRow {
    pub(super) block: usize,
    node: Arc<TextViewNode>,
    item: Option<usize>,
    fragment: Range<usize>,
    ancestors: Arc<[(Arc<TextViewNode>,usize)]>,
    source: Option<Range<usize>>,
}
impl DocumentRow {
    pub(super) fn same_identity(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.node,&other.node) && self.item==other.item && self.fragment==other.fragment && self.block==other.block
    }
    pub(super) fn source(&self) -> Option<&Range<usize>> { self.source.as_ref() }
}
pub(super) fn document_rows(document: &super::TextViewDocument) -> Vec<DocumentRow> {
    fn list_rows(list:&Arc<TextViewNode>,block:usize,ancestors:&[(Arc<TextViewNode>,usize)],rows:&mut Vec<DocumentRow>) {
        for (index,item) in list.children.iter().enumerate() {
            let mut first=0;
            for child_index in 0..=item.children.len() {
                let nested=item.children.get(child_index).filter(|child|matches!(child.kind,TextViewNodeKind::List{..}));
                if child_index==item.children.len() || nested.is_some() {
                    if first<child_index || (first==0 && child_index==0) {
                        let source=match (item.children.get(first).and_then(|child|child.source_range.as_ref()),child_index.checked_sub(1).and_then(|last|item.children.get(last)).and_then(|child|child.source_range.as_ref())) {
                            (Some(start),Some(end))=>Some(start.start..end.end),
                            _=>item.source_range.clone(),
                        };
                        rows.push(DocumentRow{block,node:list.clone(),item:Some(index),fragment:first..child_index,ancestors:ancestors.into(),source});
                    }
                    if let Some(nested)=nested {
                        let mut path=ancestors.to_vec();path.push((list.clone(),index));
                        list_rows(nested,block,&path,rows);
                        first=child_index+1;
                    }
                }
            }
        }
    }
    let mut rows=Vec::new();
    for (block,node) in document.blocks().iter().enumerate() {
        if matches!(node.kind,TextViewNodeKind::List{..}) {list_rows(node,block,&[],&mut rows);} else {
            rows.push(DocumentRow{block,node:node.clone(),item:None,fragment:0..0,ancestors:Arc::from([]),source:node.source_range.clone()});
        }
    }
    rows
}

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
    marker_column:Option<((gpui::TextStyle,Pixels,usize,ListMarkerStyle,Pixels,Pixels),Pixels)>,
    #[cfg(feature="syntax")] syntax:Option<Task<()>>,
}
#[derive(Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
enum RenderErrorPart{Syntax,Image(usize)}
pub(super) enum DragSelection{Word(Range<usize>),Block(Range<usize>)}
impl Default for NodeCache{fn default()->Self{Self{text:None,rich:Default::default(),code:None,errors:BTreeMap::new(),marker_column:None,#[cfg(feature="syntax")]syntax:None}}}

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
fn is_task_list(node: &TextViewNode) -> bool {
    matches!(node.kind, TextViewNodeKind::List { .. }) && node.children.iter().any(|item| matches!(item.kind, TextViewNodeKind::ListItem { checked: Some(_) }))
}
fn block_layout(node:&TextViewNode,appearance:&TextViewTextAppearance,window:&Window)->crate::document_host::DocumentBlockLayout{
    let mut first=node;
    while matches!(first.kind,TextViewNodeKind::List{..}|TextViewNodeKind::ListItem{..}|TextViewNodeKind::BlockQuote){
        let Some(child)=first.children.first() else{break;};first=child;
    }
    let first_line_height=if matches!(first.kind,TextViewNodeKind::Paragraph|TextViewNodeKind::Heading(_)){
        let mut style=window.text_style().clone();style.refine(&appearance.body);style.refine(&role_style(first,appearance));
        Some(style.line_height_in_pixels(window.rem_size()))
    }else{None};
    crate::document_host::DocumentBlockLayout{first_line_height}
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
        let now=std::time::Instant::now();let elapsed=self.drag_frame.map_or(1./60.,|previous|now.duration_since(previous).as_secs_f32().min(0.05));self.drag_frame=Some(now);
        let delta=crate::scroll_area::pointer_scroll_delta(position.y,geometry.element.top(),geometry.element.bottom(),elapsed);
        if delta!=px(0.){self.list.scroll_by(delta);window.request_animation_frame();cx.notify();}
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
        let host=config.host.as_ref().and_then(|host|node.source_range.as_ref().and_then(|range|host.leaf(range)));
        if host.is_some()&&let Some(range)=node.editable_trailing_whitespace(&self.source){
            let mut span=RichTextSpan::new(self.source[range].to_owned());span.style=role_style(node,&config.appearance.text);plan.spans.push(span);
        }
        if host.is_some()&&plan.spans.is_empty(){let mut span=RichTextSpan::new("");span.style=role_style(node,&config.appearance.text);plan.spans.push(span);}
        let selected=if host.is_some(){0..0}else{self.selection.range()};let selection_color=config.appearance.selection.unwrap_or_else(||window.text_style().color.opacity(0.25));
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
        let host_measure=host.clone();
        let mut wrapper=div().id(("text-view-text",key)).relative().flex().flex_col().w_full().min_w_0().child(background).child(text)
            .on_prepainted(move|bounds,window,_|{
                if let Some(host)=&host_measure{host.register_rich(&rich,bounds,window);}
                let region=measured_region(&range,&mapping,&rich,window);
                *selection_region.borrow_mut()=Some(region.clone());
                if region.hit_bounds.is_empty(){return;}
                for link in &links{for bounds in region.local_bounds(link.range.clone()){
                    if let Some(bounds)=region.geometry.to_window(bounds){let bounds=bounds.intersect(&region.hit_bounds);if !bounds.is_empty(){link_regions.borrow_mut().push(LinkRegion{hit:link.hit.clone(),bounds});}}
                }}
                let mut regions=regions.borrow_mut();if let Some(old)=regions.iter_mut().find(|old|old.range==range){*old=region;}else{regions.push(region);}
            });
        if let Some(host)=host{wrapper=wrapper.child(canvas(|_,_,_|(),move|_,(),window,_|host.paint(window)).absolute().size_full());}
        wrapper.text_style().refine(&config.appearance.text.body);
        wrapper.text_style().refine(&role_style(node,&config.appearance.text));
        wrapper.text_style().refine(&config.style.text);
        if let TextViewNodeKind::Heading(level)=node.kind{wrapper=wrapper.role(gpui::Role::Heading).aria_level(level as usize);}
        wrapper.into_any_element()
    }
    fn block_gap(previous:Option<&TextViewNode>,node:&TextViewNode,appearance:&TextViewAppearance)->Pixels{
        let Some(previous)=previous else{return px(0.);};
        match (&previous.kind,&node.kind){
            (TextViewNodeKind::Rule,_)|(_,TextViewNodeKind::Rule)=>appearance.rule_gap,
            (TextViewNodeKind::Heading(_),_)=>appearance.after_heading_gap,
            (_,TextViewNodeKind::Heading(1|2))=>appearance.heading_gap,
            (_,TextViewNodeKind::Heading(_))=>appearance.subheading_gap,
            _=>appearance.block_gap,
        }
    }
    fn list_child_gap(previous: Option<&TextViewNode>, node: &TextViewNode, appearance: &TextViewAppearance) -> Pixels {
        match previous {
            None => px(0.),
            Some(previous) if matches!(node.kind, TextViewNodeKind::List { .. }) || matches!((&previous.kind, &node.kind), (TextViewNodeKind::Paragraph, TextViewNodeKind::Paragraph)) => appearance.item_gap,
            Some(previous) => Self::block_gap(Some(previous), node, appearance),
        }
    }
    fn children_element(&mut self,nodes:&[Arc<TextViewNode>],config:&Presentation,window:&mut Window,cx:&mut Context<Self>)->Div{
        let mut root=div().flex().flex_col().min_w_0().w_full();
        for (index,node) in nodes.iter().enumerate(){
            let gap=Self::block_gap(index.checked_sub(1).map(|index|nodes[index].as_ref()),node,&config.appearance);
            root=root.child(div().flex_none().min_w_0().mt(gap).child(self.document_block_element(node,config,window,cx)));
        }
        root
    }
    fn document_block_element(&mut self,node:&Arc<TextViewNode>,config:&Presentation,window:&mut Window,cx:&mut Context<Self>)->gpui::AnyElement{
        let content=self.node_element(node,config,window,cx);
        match(&config.host,&node.source_range){(Some(host),Some(source))=>host.frame_block(source,block_layout(node,&config.appearance.text,window),content,window,cx),_=>content}
    }
    fn list_metrics(&mut self,node:&Arc<TextViewNode>,start:Option<u32>,config:&Presentation,window:&mut Window)->(Pixels,Pixels,Hsla) {
        let key=Arc::as_ptr(node) as usize;
                let mut body_style=window.text_style();body_style.refine(&config.appearance.text.body);
                let body_size=body_style.font_size.to_pixels(window.rem_size());
                let body_height=body_style.line_height.to_pixels(body_size.into(),window.rem_size());
                let mut marker_style=body_style.clone();marker_style.refine(&config.appearance.text.list_marker);
                let marker_size=marker_style.font_size.to_pixels(window.rem_size());
                let base_column = if is_task_list(node) { config.appearance.task_size + config.appearance.task_gap } else { config.appearance.list_indent };
                let marker_column = if start.is_some() {
                    let signature = (marker_style.clone(), window.rem_size(), config.list_depth, config.appearance.list_marker_style, base_column, config.appearance.marker_gap);
                    let entry = self.cache.entry(key).or_default();
                    if entry.marker_column.as_ref().is_none_or(|(previous,_)| *previous != signature) {
                        let width = (0..node.children.len()).fold(base_column, |width,index| {
                            let text = list_marker(start,index,config.list_depth,config.appearance.list_marker_style);
                            let line = window.text_system().shape_line(text.clone().into(),marker_size,&[marker_style.to_run(text.len())],None);
                            width.max(line.width.ceil()+config.appearance.marker_gap)
                        });
                        entry.marker_column = Some((signature,width));
                    }
                    entry.marker_column.as_ref().expect("A list has a measured marker column").1
                } else { base_column };
        let marker_color = config.appearance.text.bullet_marker.as_ref().and_then(|style| style.color)
            .or(config.appearance.text.list_marker.color).or(config.style.text.color).unwrap_or(body_style.color);
        (marker_column,body_height,marker_color)
    }
    fn list_element(&mut self,node:&Arc<TextViewNode>,start:Option<u32>,items:Range<usize>,config:&Presentation,window:&mut Window,cx:&mut Context<Self>)->gpui::AnyElement {
        let key=Arc::as_ptr(node) as usize;
                let (marker_column,body_height,marker_color)=self.list_metrics(node,start,config,window);
                let mut list=div().id(SharedString::from(format!("text-view-list-{key}-{}-{}",items.start,config.item_fragment.as_ref().map_or(0,|range|range.start)))).role(gpui::Role::List).flex().flex_col().w_full().min_w_0();
                let first = items.start;
                for index in items {
                    let item = &node.children[index];
                    let checked=match item.kind{TextViewNodeKind::ListItem{checked}=>checked,_=>None};
                    let marker=if config.item_fragment.as_ref().is_some_and(|range|range.start>0) {div().flex_none().w(marker_column).into_any_element()} else { match checked{
                        Some(checked)=>{
                            let action=config.task_handler.as_ref().map(|handler|{let handler=handler.clone();let item=item.clone();Rc::new(move|value,window:&mut Window,cx:&mut App|handler(&item,value,window,cx)) as TaskToggle});
                            let body=if let (Some(render),Some(action))=(&config.editable_task,action.clone()){render(("text-view-task-control",Arc::as_ptr(item) as usize).into(),checked,action,window,cx)}else if let Some(render)=&config.task_control{render(("text-view-task-control",Arc::as_ptr(item) as usize).into(),checked,window,cx)}else if let Some(render)=&config.task_marker{render(checked,window,cx)}else{
                                div().size(config.appearance.task_size).flex().items_center().justify_center()
                                    .when(!checked,|marker|marker.border_1().rounded(config.appearance.task_radius))
                                    .when(checked,|marker|marker.child("✓")).into_any_element()
                            };
                            div().id(("text-view-task",Arc::as_ptr(item) as usize))
                                .when(config.task_control.is_none(),|marker|marker.role(gpui::Role::CheckBox).aria_toggled(gpui::Toggled::from(checked)).aria_disabled(action.is_none()))
                                .when(config.editable_task.is_none(),|marker|marker.when_some(action,|marker,action|marker.on_click(move|_,window,cx|{action(!checked,window,cx);cx.stop_propagation();})))
                                .flex_none().w(marker_column).h(body_height).flex().items_center().child(body).into_any_element()
                        }
                        None if start.is_none() && config.bullet_marker.is_some() => {
                            let render = config.bullet_marker.as_ref().expect("An unordered marker renderer is configured");
                            div().flex_none().w(marker_column).h(body_height).flex().items_center().justify_center()
                                .child(render(config.list_depth,marker_color,window,cx)).into_any_element()
                        }
                        None=>{
                            let mut glyph=div().line_height(body_height).whitespace_nowrap();
                            glyph.text_style().refine(&config.appearance.text.list_marker);
                            let bullet_style=start.is_none().then_some(config.appearance.text.bullet_marker.as_ref()).flatten();
                            if let Some(style)=bullet_style{glyph.text_style().refine(style);}
                            div().flex_none().w(marker_column)
                                .pr(if bullet_style.is_some(){px(0.)}else{config.appearance.marker_gap})
                                .h(body_height).flex().items_center().justify_center()
                                .child(glyph.child(list_marker(start,index,config.list_depth,config.appearance.list_marker_style))).into_any_element()
                        },
                    }
                    };
                    let mut content=div().flex_1().min_w_0().flex().flex_col();
                    for (child_index,child) in item.children.iter().enumerate().filter(|(index,_)| config.item_fragment.as_ref().is_none_or(|range|range.contains(index))){
                        let nested=matches!(child.kind,TextViewNodeKind::List{..});
                        let previous = child_index.checked_sub(1).filter(|index|config.item_fragment.as_ref().is_none_or(|range|range.contains(index))).map(|index| item.children[index].as_ref());
                        let mut block=div().min_w_0().mt(Self::list_child_gap(previous, child, &config.appearance));
                        if checked==Some(true)&&matches!(child.kind,TextViewNodeKind::Paragraph){block=block.line_through();}
                        let mut child_config=config.clone();child_config.item_fragment=None;
                        if nested && checked.is_some() && is_task_list(child) { block = block.ml(config.appearance.nested_indent - marker_column); }
                        if nested{child_config.list_depth += 1;let mut appearance=(*config.appearance).clone();appearance.list_indent=appearance.nested_indent;child_config.appearance=Rc::new(appearance);}
                        content=content.child(block.child(self.document_block_element(child,&child_config,window,cx)));
                    }
                    let row = div().id(SharedString::from(format!("text-view-item-{}-{}",Arc::as_ptr(item) as usize,config.item_fragment.as_ref().map_or(0,|range|range.start)))).role(gpui::Role::ListItem).flex().items_start().w_full().child(marker).child(content).into_any_element();
                    let row = match (&config.host, &item.source_range) {
                        (Some(host), Some(source)) => window.with_element_context(crate::document_host::ListItemFragment { continuation: config.item_fragment.as_ref().is_some_and(|range|range.start>0) }, |window| host.frame_list_item(source, block_layout(item, &config.appearance.text, window), row, window, cx)),
                        _ => row,
                    };
                    list=list.child(div().min_w_0().mt(if index==first{px(0.)}else{config.appearance.item_gap}).child(row));
                }
                list.into_any_element()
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
                self.list_element(node, *start, 0..node.children.len(), config, window, cx)

            }
            TextViewNodeKind::Code{text,..}=>{
                let code=self.code_state(node,text,cx);
                let element=if let Some(render)=&config.code{render(&code,node,window,cx)}else{
                    let mut content=StyleRefinement::default().py(px(12.));content.text.refine(&config.appearance.text.code);
                    CodeBlock::new(&code).content_style(content).row_style(StyleRefinement::default().px(px(12.)))
                        .bg(window.text_style().color.opacity(0.06)).rounded(px(4.)).w_full().into_any_element()
                };
                let element=ElementContextScope::new(ReadOnlyTextScope{focus:self.focus.clone(),selection:self.selection.range(),source_start:node.text_range.start,regions:self.regions.clone()},element).into_any_element();
                if let Some(host)=config.host.as_ref().and_then(|host|node.source_range.as_ref().and_then(|range|host.leaf(range))){ElementContextScope::new(host,element).into_any_element()}else{element}
            }
            TextViewNodeKind::Table{alignments}=>{
                let mut table_config = config.clone();
                if config.table_factory.is_some() {
                    let mut appearance = (*config.appearance).clone();
                    appearance.text.body.color = None;
                    table_config.appearance = Rc::new(appearance);
                }
                let config = &table_config;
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
        let cell=cell.child(self.inline_element(node,config,window,cx)).into_any_element();
        match (&config.host,&node.source_range) {(Some(host),Some(source))=>host.frame_cell(source,cell,window,cx),_=>cell}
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
        if self.body_style != config.body_style {
            let anchor=self.list.logical_scroll_top();
            self.list.splice(0..self.rows.len(),self.rows.len());
            self.list.scroll_to(anchor);
            self.list_height_hint=None;
            self.body_style=config.body_style.clone();
        }
        if config.height.is_some(){self.scroll_selection(window,cx);}
        self.regions.borrow_mut().clear();
        self.link_regions.borrow_mut().clear();
        if let Some(host)=&config.host{host.begin_frame();}
        let mut scroll_controller=None;
        let content=match self.document.clone(){
            Err(error)=>div().id("text-view-parse-error").role(gpui::Role::Alert).child(error.to_string()).into_any_element(),
            Ok(document)=>{
                if let Some(height)=config.height{
                    let controller=ScrollViewport::for_list(("text-view-scroll",cx.entity_id()).into(),self.list.clone(),window,cx);
                    let measured = self.measure_block.take().map(|index| (index, Rc::new(std::cell::Cell::new(None))));
                    let controller = if let Some((index, layout)) = &measured {
                        controller.list_target(*index, layout.clone())
                    } else { controller };
                    let owner=cx.entity().downgrade();let item_config=config.clone();let rows=self.rows.clone();
                    let list=gpui::list(self.list.clone(),move|index,window,cx|{
                        owner.upgrade().expect("A mounted TextView owns its list").update(cx,|state,cx|{
                            let row_info=&rows[index];
                            let node=&row_info.node;
                            let gap=match row_info.item {
                                Some(item) if row_info.fragment.start>0 => {
                                    let children=&node.children[item].children;
                                    Self::list_child_gap(row_info.fragment.start.checked_sub(1).map(|index|children[index].as_ref()),&children[row_info.fragment.start],&item_config.appearance)
                                },
                                Some(item) if item > 0 || !row_info.ancestors.is_empty() => item_config.appearance.item_gap,
                                _=>Self::block_gap(row_info.block.checked_sub(1).map(|index|document.blocks()[index].as_ref()),node,&item_config.appearance),
                            };
                            let content=if let Some(item)=row_info.item {
                                let TextViewNodeKind::List{start}=node.kind else {unreachable!("A list row belongs to a list")};
                                let mut row_config=item_config.clone();
                                row_config.list_depth=row_info.ancestors.len();
                                if row_config.list_depth>0 {let mut appearance=(*row_config.appearance).clone();appearance.list_indent=appearance.nested_indent;row_config.appearance=Rc::new(appearance);}
                                row_config.item_fragment=Some(row_info.fragment.clone());
                                let mut indent=px(0.);
                                for (depth,(ancestor,parent_item)) in row_info.ancestors.iter().enumerate() {
                                    let mut ancestor_config=item_config.clone();ancestor_config.list_depth=depth;
                                    if depth>0 {let mut appearance=(*ancestor_config.appearance).clone();appearance.list_indent=appearance.nested_indent;ancestor_config.appearance=Rc::new(appearance);}
                                    let TextViewNodeKind::List{start}=ancestor.kind else {unreachable!("A list ancestor is a list")};
                                    let column=state.list_metrics(ancestor,start,&ancestor_config,window).0;
                                    let child_list=row_info.ancestors.get(depth+1).map(|(list,_)|list).unwrap_or(node);
                                    indent+=if matches!(ancestor.children[*parent_item].kind,TextViewNodeKind::ListItem{checked:Some(_)}) && is_task_list(child_list) {item_config.appearance.nested_indent}else{column};
                                }
                                let content=div().ml(indent).min_w_0().child(state.list_element(node,start,item..item+1,&row_config,window,cx)).into_any_element();
                                let top=&document.blocks()[row_info.block];
                                match (&item_config.host,&top.source_range) {
                                    (Some(host),Some(source))=>host.frame_block(source,block_layout(top,&item_config.appearance.text,window),content,window,cx),
                                    _=>content,
                                }
                            }else{state.document_block_element(node,&item_config,window,cx)};
                            let content=if let Some(style)=&item_config.body_style {
                                let mut style=style.clone();
                                style.padding.top=None;style.padding.bottom=None;
                                let mut body=div().w_full().min_w_0().child(content);
                                body.style().refine(&style);body.into_any_element()
                            }else{content};
                            let row = div().min_w_0().w_full().pt(gap).child(content);
                            if let Some((target, layout)) = &measured && *target == index {
                                crate::scroll_area::MeasuredLayout::new(row, layout.clone()).into_any_element()
                            } else { row.into_any_element() }
                        })
                    }).w_full().h_full();
                    let mut list=list;
                    if let Some(style)=&config.body_style {
                        list.style().padding.top=style.padding.top;
                        list.style().padding.bottom=style.padding.bottom;
                    }
                    let list=controller.bind_list(list);
                    let mut area=controller.clone().presentation(list);
                    if let Some(fade)=config.fade{area=area.scroll_fade(fade);}
                    if let Some(bar)=&config.scrollbar{area=area.scrollbar(bar(gpui::Axis::Vertical,window,cx));}
                    scroll_controller=Some(controller);
                    div().id("text-view-viewport").w_full().h(height).min_w_0().min_h_0().child(area).into_any_element()
                }else{
                    let content=self.children_element(document.blocks(),&config,window,cx);
                    if let Some(style)=&config.body_style {
                        let mut body=div().w_full().min_w_0().child(content);
                        body.style().refine(style);body.into_any_element()
                    }else{content.into_any_element()}
                }
            }
        };
        if config.host.is_some(){
            let frame=config.host.clone().expect("Hosted document has a frame collector");
            let mut hosted=div().id("text-view-hosted-document").min_w_0().w_full().child(content).on_prepainted(move|_,_,_|frame.complete_frame());
            hosted.text_style().refine(&config.appearance.text.body);hosted.style().refine(&config.style);
            return hosted;
        }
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
    fn graphic_bullet_composition_preserves_first_line_alignment_and_list_semantics(cx: &mut TestAppContext) {
        type Markers = Rc<std::cell::RefCell<std::collections::BTreeMap<usize, (Hsla, gpui::Bounds<Pixels>)>>>;
        struct Probe { state: Entity<TextViewState>, markers: Markers }
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut appearance = appearance();
                appearance.text.body.color = Some(gpui::rgb(0x654321).into());
                let markers = self.markers.clone();
                div().w(px(240.)).child(TextView::new(&self.state).appearance(appearance)
                    .bullet_marker(move |depth, color, _, _| {
                        let markers = markers.clone();
                        div().size(px(6.)).bg(color).on_prepainted(move |bounds, window, _| {
                            markers.borrow_mut().insert(depth, (color, window.element_to_window(bounds)));
                        }).into_any_element()
                    }))
            }
        }
        let source = format!("- Parent {}\n  - Child\n    - Grandchild", "wrapped text ".repeat(10));
        let (view, cx) = cx.add_window_view(|_, cx| Probe {
            state: cx.new(|cx| TextViewState::markdown(source.clone(), cx)), markers: Rc::default(),
        });
        draw(cx);
        let (state, markers) = view.read_with(cx, |view, _| (view.state.clone(), view.markers.clone()));
        let markers = markers.borrow();
        assert_eq!(markers.keys().copied().collect::<Vec<_>>(), vec![0, 1, 2]);
        state.read_with(cx, |state, _| {
            assert_eq!(state.source.to_string(), source);
            for (depth, prefix) in [(0, "Parent"), (1, "Child"), (2, "Grandchild")] {
                let rich = state.cache.values().map(|entry| &entry.rich)
                    .find(|rich| rich.layout().is_some_and(|layout| layout.text().starts_with(prefix))).unwrap();
                let layout = rich.layout().unwrap();
                if depth == 0 { assert!(layout.lines().len() > 1); }
                let line = &layout.lines()[0];
                let center = rich.bounds().unwrap().top() + line.bounds.top() + line.bounds.size.height / 2.;
                assert!((markers[&depth].1.center().y - center).abs() < px(0.01));
                assert_eq!(markers[&depth].0, Hsla::from(gpui::rgb(0x654321)));
            }
        });
        for source in ["1. Number\n2. Second", "- [ ] Task\n- [x] Done"] {
            let (view, cx) = cx.cx.add_window_view(|_, cx| Probe {
                state: cx.new(|cx| TextViewState::markdown(source, cx)), markers: Rc::default(),
            });
            draw(cx);
            assert!(view.read_with(cx, |view, _| view.markers.borrow().is_empty()));
        }
    }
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
    fn long_lists_virtualize_items_and_reach_the_last_source_range(cx:&mut TestAppContext) {
        let source=(0..10_000).map(|index|format!("- Item {index}\n  - Child {index}\n")).collect::<String>();
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown(source,cx)),height:Some(px(180.)),links:Rc::default()});
        cx.update(|window,_|window.simulate_a11y_activation().unwrap());
        let state=document(&view,cx);cx.run_until_parked();draw(cx);cx.run_until_parked();draw(cx);
        assert_eq!(state.read_with(cx,|state,_|state.rows.len()),20_000);
        assert!(state.read_with(cx,|state,_|state.cache.len())<100,"Offscreen list items must not be rendered");
        state.update(cx,|state,cx|{state.list.scroll_to_end();cx.notify();});draw(cx);
        assert!(state.read_with(cx,|state,_|state.list.logical_scroll_top().item_ix)>9900);
        assert!(state.read_with(cx,|state,_|state.regions.borrow().iter().any(|region|region.range.end>=state.selection.text.trim_end().len())));
    }
    #[gpui::test]
    fn one_large_nested_branch_is_virtualized_and_continuations_keep_source_order(cx:&mut TestAppContext) {
        let source=format!("- Parent\n{}\n  Continuation after children.\n\nEnd.",(0..10_000).map(|index|format!("  - Child {index}\n")).collect::<String>());
        let (view,cx)=cx.add_window_view(|_,cx|Host{state:cx.new(|cx|TextViewState::markdown(source,cx)),height:Some(px(180.)),links:Rc::default()});
        let state=document(&view,cx);cx.run_until_parked();draw(cx);cx.run_until_parked();draw(cx);
        assert!(state.read_with(cx,|state,_|state.cache.len())<100);
        state.read_with(cx,|state,_| {
            assert!(state.rows.len()>10_000);
            for pair in state.rows.windows(2) {if let (Some(left),Some(right))=(pair[0].source(),pair[1].source()){assert!(left.end<=right.start,"Fragments must follow Markdown order");}}
        });
        state.update(cx,|state,cx|{state.list.scroll_to_end();cx.notify();});draw(cx);
        assert!(state.read_with(cx,|state,_|state.regions.borrow().iter().any(|region|region.range.end>=state.selection.text.trim_end().len())));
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

#[test]
fn hierarchical_markers_preserve_numeric_source_semantics() {
    use ListMarkerStyle::{Hierarchical, Uniform};
    assert_eq!(list_marker(None, 0, 0, Hierarchical), "•");
    assert_eq!(list_marker(None, 0, 1, Hierarchical), "◦");
    assert_eq!(list_marker(None, 0, 2, Hierarchical), "▪");
    assert_eq!(list_marker(None, 0, 3, Hierarchical), "•");
    assert_eq!(list_marker(Some(1), 0, 0, Hierarchical), "1.");
    assert_eq!(list_marker(Some(1), 1, 1, Hierarchical), "b.");
    assert_eq!(list_marker(Some(1), 25, 1, Hierarchical), "z.");
    assert_eq!(list_marker(Some(1), 26, 1, Hierarchical), "aa.");
    assert_eq!(list_marker(Some(1), 3, 2, Hierarchical), "iv.");
    assert_eq!(list_marker(Some(1), 8, 2, Hierarchical), "ix.");
    assert_eq!(list_marker(Some(0), 0, 2, Hierarchical), "0.");
    assert_eq!(list_marker(Some(1), 1, 2, Uniform), "2.");
}

#[cfg(test)]
#[gpui::test]
fn document_body_metrics_survive_a_table_factory_style(cx: &mut gpui::TestAppContext) {
    struct DocumentTable { state: Entity<TextViewState> }
    impl Render for DocumentTable {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = TextViewAppearance::default();
            appearance.text.body = StyleRefinement::default().text_size(px(16.)).line_height(px(24.)).text;
            div().w(px(500.)).child(TextView::new(&self.state).appearance(appearance).table_factory(|id, columns, rows, _, _| {
                Table::new(id).columns(columns).rows(rows).text_size(px(12.)).line_height(px(18.))
            }))
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| DocumentTable { state: cx.new(|cx| TextViewState::markdown("| Header |\n| --- |\n| Content |", cx)) });
    crate::test_support::draw(cx);
    view.read_with(cx, |view, cx| view.state.read_with(cx, |state, _| {
        let table = &state.document().unwrap().blocks()[0];
        let cell = &table.children[1].children[0];
        let layout = state.cache[&(Arc::as_ptr(cell) as usize)].rich.layout().unwrap();
        assert_eq!(layout.lines()[0].bounds.size.height, px(24.));
    }));
}

#[test]
fn consecutive_headings_use_the_shared_after_heading_gap() {
    let node = |kind| TextViewNode { kind, children: Arc::from([]), source_range: None, text_range: 0..0 };
    let appearance = TextViewAppearance::default();
    assert_eq!(TextViewState::block_gap(Some(&node(TextViewNodeKind::Heading(1))), &node(TextViewNodeKind::Heading(2)), &appearance), appearance.after_heading_gap);
}

#[test]
fn list_children_keep_paragraph_rhythm_without_collapsing_other_blocks() {
    let node = |kind| TextViewNode { kind, children: Arc::from([]), source_range: None, text_range: 0..0 };
    let appearance = TextViewAppearance::default();
    let paragraph = node(TextViewNodeKind::Paragraph);
    let code = node(TextViewNodeKind::Code { text: "code".into(), language: None, metadata: None });
    assert_eq!(TextViewState::list_child_gap(Some(&paragraph), &paragraph, &appearance), appearance.item_gap);
    assert_eq!(TextViewState::list_child_gap(Some(&paragraph), &code, &appearance), appearance.block_gap);
    assert_eq!(TextViewState::list_child_gap(Some(&node(TextViewNodeKind::Heading(2))), &paragraph, &appearance), appearance.after_heading_gap);
}

#[cfg(test)]
#[gpui::test]
fn nested_task_controls_follow_the_configured_sub_indent(cx: &mut gpui::TestAppContext) {
    struct Tasks { state: Entity<TextViewState>, positions: Rc<std::cell::RefCell<Vec<Pixels>>> }
    impl Render for Tasks {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let positions = self.positions.clone();
            div().w(px(500.)).child(TextView::new(&self.state).task_control(move |_, _, _, _| {
                let positions = positions.clone();
                div().size(px(16.)).on_prepainted(move |bounds, window, _| positions.borrow_mut().push(window.element_to_window(bounds).left())).into_any_element()
            }))
        }
    }
    let positions = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|_, cx| Tasks { state: cx.new(|cx| TextViewState::markdown("- [ ] Parent\n  - [ ] Child", cx)), positions: positions.clone() });
    crate::test_support::draw(cx);
    view.read_with(cx, |view, _| {
        let positions = view.positions.borrow();
        assert!(positions.len() >= 2);
        assert_eq!(positions[1] - positions[0], TextViewAppearance::default().nested_indent);
    });
}

#[cfg(test)]
#[gpui::test]
fn empty_heading_keeps_its_configured_line_height(cx: &mut gpui::TestAppContext) {
    struct Heading { state: Entity<TextViewState> }
    impl Render for Heading {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = TextViewAppearance::default();
            appearance.text.body = StyleRefinement::default().text_size(px(13.)).line_height(px(20.)).text;
            appearance.text.h1 = StyleRefinement::default().text_size(px(28.)).line_height(px(34.)).text;
            div().w(px(500.)).child(TextView::new(&self.state).appearance(appearance))
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| Heading { state: cx.new(|cx| TextViewState::markdown("# ", cx)) });
    crate::test_support::draw(cx);
    view.read_with(cx, |view, cx| view.state.read_with(cx, |state, _| {
        let node = &state.document().unwrap().blocks()[0];
        let layout = state.cache[&(Arc::as_ptr(node) as usize)].rich.layout().unwrap();
        assert_eq!(layout.lines()[0].bounds.size.height, px(34.));
    }));
}

#[cfg(test)]
#[gpui::test]
fn body_layout_keeps_the_virtual_viewport_full_width(cx: &mut gpui::TestAppContext) {
    struct Document { state: Entity<TextViewState> }
    impl Render for Document {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance=TextViewAppearance::default();
            appearance.text.body=StyleRefinement::default().text_size(px(13.)).line_height(px(20.)).text;
            appearance.block_gap=px(12.);
            div().w(px(800.)).child(TextView::new(&self.state).appearance(appearance).viewport_height(px(180.))
                .body_style(StyleRefinement::default().max_w(px(400.)).mx_auto().px(px(24.)).py(px(20.))))
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| Document {
        state: cx.new(|cx| TextViewState::markdown("First paragraph.\n\nSecond paragraph.", cx)),
    });
    crate::test_support::draw(cx);
    view.read_with(cx, |view, cx| view.state.read_with(cx, |state, _| {
        assert_eq!(state.list.viewport_bounds().size.width, px(800.));
        let regions=state.regions.borrow();
        assert_eq!(regions[0].geometry.element.left(),px(224.));
        assert_eq!(regions[0].geometry.element.top(),px(20.));
        assert_eq!(regions[1].geometry.element.top()-regions[0].geometry.element.bottom(),px(12.));
    }));
}

#[cfg(test)]
#[gpui::test]
fn body_layout_reflows_virtual_rows_without_resetting_the_scroll_anchor(cx: &mut gpui::TestAppContext) {
    struct Document { state: Entity<TextViewState>, width: Pixels }
    impl Render for Document {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(800.)).child(TextView::new(&self.state).viewport_height(px(180.))
                .body_style(StyleRefinement::default().max_w(self.width).mx_auto().px(px(24.)).py(px(20.))))
        }
    }
    let source=(0..1000).map(|i|format!("Paragraph {i}: {}\n\n","wrapped words ".repeat(12))).collect::<String>();
    let (view,cx)=cx.add_window_view(|_,cx|Document{state:cx.new(|cx|TextViewState::markdown(source,cx)),width:px(400.)});
    cx.run_until_parked();crate::test_support::draw(cx);
    let state=view.read_with(cx,|view,_|view.state.clone());
    state.update(cx,|state,cx|{state.list.scroll_to(gpui::ListOffset{item_ix:300,offset_in_item:px(0.)});cx.notify();});
    crate::test_support::draw(cx);
    let before=state.read_with(cx,|state,_|state.list.bounds_for_item(300).unwrap().size.height);
    view.update(cx,|view,cx|{view.width=px(200.);cx.notify();});
    crate::test_support::draw(cx);
    state.read_with(cx,|state,_|{
        assert_eq!(state.list.logical_scroll_top().item_ix,300);
        assert!(state.list.bounds_for_item(300).unwrap().size.height>before);
        assert!(state.cache.len()<100,"Body layout must retain virtual rendering");
        assert_eq!(state.list.viewport_bounds().size.width,px(800.));
    });
    state.update(cx,|state,cx|{state.list.scroll_to_end();cx.notify();});crate::test_support::draw(cx);
    state.read_with(cx,|state,_|{
        let end=state.regions.borrow().iter().map(|r|r.geometry.element.bottom()).max().unwrap();
        assert_eq!(end,state.list.viewport_bounds().bottom()-px(20.));
    });
}

#[cfg(test)]
#[gpui::test]
fn body_layout_applies_once_to_static_nested_lists_tables_and_code(cx: &mut gpui::TestAppContext) {
    struct Document { state: Entity<TextViewState> }
    impl Render for Document {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(800.)).child(TextView::new(&self.state)
                .body_style(StyleRefinement::default().max_w(px(400.)).mx_auto().px(px(24.)).py(px(20.))))
        }
    }
    let source="Paragraph\n\n- Parent\n  - Child\n    - Grandchild\n\n| Name | Value |\n| --- | --- |\n| One | Two |\n\n```rust\nlet ready = true;\n```";
    let (view,cx)=cx.add_window_view(|_,cx|Document{state:cx.new(|cx|TextViewState::markdown(source,cx))});
    crate::test_support::draw(cx);
    view.read_with(cx,|view,cx|view.state.read_with(cx,|state,_|{
        let regions=state.regions.borrow();
        assert_eq!(regions[0].geometry.element.left(),px(224.));
        assert_eq!(regions[0].geometry.element.top(),px(20.));
        assert!(regions.len()>=8,"Native paragraph, nested leaves and table cells must remain registered");
        for region in regions.iter(){assert!(region.geometry.element.left()>=px(224.));assert!(region.geometry.element.right()<=px(576.));}
        assert_eq!(state.source,source);
        assert!(state.cache.values().any(|entry|entry.code.is_some()));
    }));
}
