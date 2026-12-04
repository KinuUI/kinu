use super::{TextViewDocument, TextViewFormat, TextViewParseError};
use super::view::NodeCache;
use crate::input::{Buffer, ReadOnlyTextRegion};
use gpui::{AppContext, Context, FocusHandle, Focusable, ListAlignment, ListState, SharedString, Task, px};
use std::{cell::RefCell, collections::{HashMap, HashSet}, ops::Range, rc::Rc, sync::Arc};

const MAX_SYNC_BYTES: usize = 4 * 1024;

/// Source, parsed content, selection and retained block geometry belong to the app.
pub struct TextViewState {
    pub(super) source: String,
    pub(super) format: TextViewFormat,
    pub(super) document: Result<Arc<TextViewDocument>,TextViewParseError>,
    pub(super) selection: Buffer,
    pub(super) selecting: bool,
    pub(super) drag_selection: Option<super::view::DragSelection>,
    pub(super) drag_position: Option<gpui::Point<gpui::Pixels>>,
    pub(super) viewport_geometry: Option<crate::input::TextGeometry>,
    pub(super) drag_frame: Option<std::time::Instant>,
    pub(super) pressed_link: Option<super::view::LinkHit>,
    pub(super) hovered_link: Option<super::view::LinkHit>,
    pub(super) link_regions: Rc<RefCell<Vec<super::view::LinkRegion>>>,
    pub(super) focus: FocusHandle,
    pub(super) regions: Rc<RefCell<Vec<ReadOnlyTextRegion>>>,
    pub(super) list: ListState,
    pub(super) rows: Arc<[super::view::DocumentRow]>,
    pub(super) measure_block: Option<usize>,
    pub(super) list_height_hint: Option<gpui::Pixels>,
    pub(super) body_style: Option<gpui::StyleRefinement>,
    pub(super) cache: HashMap<usize,NodeCache>,
    pub(super) revision: u64,
    task: Option<Task<()>>,
    #[cfg(feature="syntax")]
    pub(super) languages: Option<Arc<crate::syntax::LanguageRegistry>>,
}
impl TextViewState {
    pub fn markdown(source: impl Into<SharedString>, cx:&mut Context<Self>)->Self {
        Self::new(source.into(),TextViewFormat::Markdown,cx)
    }
    pub fn html(source: impl Into<SharedString>, cx:&mut Context<Self>)->Self {
        Self::new(source.into(),TextViewFormat::Html,cx)
    }
    fn new(source:SharedString,format:TextViewFormat,cx:&mut Context<Self>)->Self {
        super::view::bind(cx);
        let document=Arc::new(TextViewDocument::parse("",format).expect("An empty document is valid"));
        let mut state=Self{source:String::new(),format,document:Ok(document),selection:Buffer::new("".into()),selecting:false,drag_selection:None,drag_position:None,viewport_geometry:None,drag_frame:None,
            pressed_link:None,hovered_link:None,link_regions:Rc::default(),focus:cx.focus_handle(),regions:Rc::default(),list:ListState::new(0,ListAlignment::Top,px(200.)),
            rows:Arc::from([]),cache:HashMap::new(),measure_block:None,revision:0,task:None,list_height_hint:None,body_style:None,
            #[cfg(feature="syntax")] languages:None,
        };
        state.set_text(source,cx);state
    }
    /// Installs an already parsed immutable document without a second parse or
    /// an asynchronous revision gap. Read-only callers retain their existing API.
    pub fn set_document(&mut self,document:Arc<TextViewDocument>,cx:&mut Context<Self>){
        self.revision+=1;self.task=None;self.source=document.source().to_string();self.format=document.format();
        let mut keys=HashSet::new();collect_keys(document.root(),&mut keys);self.apply(Ok((document,keys)),cx);
    }
    pub fn source(&self)->&str{&self.source}
    pub fn document(&self)->Result<&TextViewDocument,&TextViewParseError>{self.document.as_ref().map(AsRef::as_ref)}
    pub fn selection(&self)->Range<usize>{self.selection.range()}
    pub fn selected_text(&self)->&str{&self.selection.text[self.selection.range()]}
    pub fn parsing(&self)->bool{self.task.is_some()}
    pub fn scroll_handle(&self)->&ListState{&self.list}
    pub(crate) fn row_for_source(&self, source: &Range<usize>) -> Option<usize> {
        self.rows.iter().position(|row| row.source().is_some_and(|range| range.start <= source.start && source.end <= range.end))
    }
    pub(crate) fn measure_source(&mut self, source: &Range<usize>, cx: &mut Context<Self>) {
        self.measure_block = self.row_for_source(source);
        cx.notify();
    }

    /// Replacement and append never parse during rendering.
    pub fn set_text(&mut self,source:impl Into<SharedString>,cx:&mut Context<Self>){
        let source=source.into();if self.source==source.as_ref(){return;}
        self.source=source.to_string();self.selection=Buffer::new("".into());self.selecting=false;self.pressed_link=None;
        self.queue(cx);
    }
    pub fn push_str(&mut self,text:&str,cx:&mut Context<Self>){
        if text.is_empty(){return;}self.source.push_str(text);self.queue(cx);
    }
    fn queue(&mut self,cx:&mut Context<Self>){
        self.revision+=1;let revision=self.revision;self.task=None;
        let source:Arc<str>=self.source.as_str().into();let format=self.format;
        let previous=self.document.as_ref().ok().cloned();
        let parse=move||{
            let document=match previous {
                Some(previous) if source.starts_with(previous.source().as_ref())=>previous.appended(&source[previous.source().len()..]),
                _=>TextViewDocument::parse(source,format),
            }?;
            let mut keys=HashSet::new();collect_keys(document.root(),&mut keys);
            Ok((Arc::new(document),keys))
        };
        if self.source.len()<=MAX_SYNC_BYTES {
            self.apply(parse(),cx);return;
        }
        let work=cx.background_spawn(async move{parse()});
        self.task=Some(cx.spawn(async move|this,cx|{
            let result=work.await;
            let _=this.update(cx,|state,cx|{if state.revision==revision{state.task=None;state.apply(result,cx);}});
        }));
        cx.notify();
    }
    fn apply(&mut self,result:Result<(Arc<TextViewDocument>,HashSet<usize>),TextViewParseError>,cx:&mut Context<Self>){
        match result {
            Ok((document,keys))=>{
                let rows = super::view::document_rows(&document);
                let stable = self.rows.iter().zip(&rows).take_while(|(left,right)| left.same_identity(right)).count();
                self.list.splice(stable..self.rows.len(), rows.len()-stable);
                self.rows = rows.into();
                let preserved=document.text().starts_with(self.selection.text.as_ref());
                let text:SharedString=document.text().to_string().into();
                self.selection=if preserved{self.selection.with_appended_text(text)}else{Buffer::new(text)};
                self.cache.retain(|key,_|keys.contains(key));self.regions.borrow_mut().clear();self.link_regions.borrow_mut().clear();self.document=Ok(document);
            }
            Err(error)=>{self.document=Err(error);self.cache.clear();self.regions.borrow_mut().clear();self.list.reset(0);self.rows=Arc::from([]);self.list_height_hint=None;self.selection=Buffer::new("".into());self.selecting=false;}
        }
        cx.notify();
    }
    #[cfg(feature="syntax")]
    pub fn set_languages(&mut self,languages:Arc<crate::syntax::LanguageRegistry>,cx:&mut Context<Self>){
        self.languages=Some(languages);self.cache.clear();cx.notify();
    }
}
fn collect_keys(node:&Arc<super::TextViewNode>,keys:&mut HashSet<usize>){
    keys.insert(Arc::as_ptr(node) as usize);
    for child in node.children.iter(){collect_keys(child,keys);}
}
impl Focusable for TextViewState {
    fn focus_handle(&self,_:&gpui::App)->FocusHandle{self.focus.clone()}
}
