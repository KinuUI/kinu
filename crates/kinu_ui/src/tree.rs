//! Stable-id tree state with viewport-only rendering through GPUI's variable-height list.
use gpui::{prelude::*, AnyElement, App, Context, ElementContextScope, Entity, EventEmitter, FocusHandle, Focusable, Global, IntoElement, KeyBinding, MouseButton, Pixels, Refineable, Render, RenderOnce, SharedString, StyleRefinement, ListState, ListAlignment, Window, div, px};
use std::{collections::{HashMap, HashSet}, rc::Rc, cell::RefCell};
use std::time::Instant;
use crate::{ScrollAreaScrollbar, ScrollFade, PanelTransition, PanelPhase, PopupFade};
use crate::collapsible::{PanelMotion, BranchOpacity, PanelElement};
use crate::scroll_area::ScrollViewport;

/// Application data. A branch can remain a folder while its children load or are empty.
#[derive(Clone, Debug)]
pub struct TreeItem {
    pub id: SharedString,
    pub label: SharedString,
    children: Vec<Rc<TreeItem>>,
    folder: bool,
    expanded: bool,
    disabled: bool,
}
impl TreeItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), children: Vec::new(), folder: false, expanded: false, disabled: false }
    }
    pub fn folder(mut self, folder: bool) -> Self { self.folder = folder; self }
    pub fn child(mut self, item: TreeItem) -> Self { self.children.push(Rc::new(item)); self.folder = true; self }
    pub fn children(mut self, items: impl IntoIterator<Item=TreeItem>) -> Self { self.children.extend(items.into_iter().map(Rc::new)); self.folder = true; self }
    pub fn expanded(mut self, expanded: bool) -> Self { self.expanded = expanded; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn is_folder(&self) -> bool { self.folder }
    pub fn is_disabled(&self) -> bool { self.disabled }
    /// Returns ancestors from nearest parent to root, matching the source tree ids.
    pub fn ancestors(&self, target: &SharedString) -> Option<Vec<TreeItem>> {
        if &self.id == target { return Some(Vec::new()); }
        for child in &self.children {
            if let Some(mut path) = child.ancestors(target) { path.push(self.clone()); return Some(path); }
        }
        None
    }
    pub fn child_items(&self) -> impl ExactSizeIterator<Item=&TreeItem> { self.children.iter().map(Rc::as_ref) }
}
#[derive(Clone, Debug)]
pub struct TreeEntry {
    item: Rc<TreeItem>, depth: usize, parent: Option<SharedString>, position: usize, siblings: usize, expanded: bool, disabled: bool,
}
impl TreeEntry {
    pub fn item(&self) -> &TreeItem { &self.item }
    pub fn depth(&self) -> usize { self.depth }
    pub fn is_root(&self) -> bool { self.depth == 0 }
    pub fn parent_id(&self) -> Option<&SharedString> { self.parent.as_ref() }
    pub fn position_in_set(&self) -> usize { self.position }
    pub fn size_of_set(&self) -> usize { self.siblings }
    pub fn is_folder(&self) -> bool { self.item.folder }
    pub fn is_expanded(&self) -> bool { self.expanded }
    pub fn is_disabled(&self) -> bool { self.disabled }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeError { EmptyId, DuplicateId(SharedString), UnknownId(SharedString), NotFolder(SharedString), InvalidIndex(usize), Disabled(SharedString) }
impl std::fmt::Display for TreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Invalid tree operation: {self:?}") }
}
impl std::error::Error for TreeError {}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeEvent { Expanded(SharedString), Collapsed(SharedString), Selected(Option<SharedString>), Activated(SharedString), ContextRequested(SharedString) }
#[derive(Clone, Copy, Debug)]
pub struct TreeRowFacts { pub selected: bool, pub right_clicked: bool, pub focused: bool, pub hovered: bool }
/// Geometry of a rendered row; hidden entries and offscreen measurement probes are excluded.
#[derive(Clone, Debug)]
pub struct TreeVisibleRow { pub id: gpui::ElementId, pub bounds: gpui::Bounds<Pixels>, pub enabled: bool }
#[derive(Clone, Debug)]
pub struct TreeListFacts {
    pub bounds: gpui::Bounds<Pixels>, pub rows: Rc<[TreeVisibleRow]>,
    pub pointer_position: Option<gpui::Point<Pixels>>, pub selected: Option<gpui::ElementId>, pub focus_visible: bool,
}
type ListLayer = Rc<dyn Fn(&TreeListFacts, &mut Window, &mut App) -> AnyElement>;
type Projection = Rc<dyn Fn(&TreeListFacts) -> Option<gpui::ElementId>>;
#[derive(Default)]
struct Visual { rows: Vec<TreeVisibleRow>, pointer: Option<gpui::Point<Pixels>>, bounds: gpui::Bounds<Pixels>, projected: Option<gpui::ElementId> }
impl Visual {
    fn facts(&self, selected: Option<gpui::ElementId>, focus_visible: bool) -> TreeListFacts {
        TreeListFacts {bounds:self.bounds,rows:self.rows.iter().filter(|row|!row.bounds.intersect(&self.bounds).is_empty()).cloned().collect::<Vec<_>>().into(),pointer_position:self.pointer.filter(|pointer|self.bounds.contains(pointer)),selected,focus_visible}
    }
    fn project(&mut self, projection:&Projection) -> bool {
        let next=projection(&self.facts(None,false));let changed=next!=self.projected;self.projected=next;changed
    }
}
type RowRenderer = Rc<dyn Fn(usize, &TreeEntry, TreeRowFacts, &mut Window, &mut App) -> AnyElement>;
type BarRenderer = Rc<dyn Fn(&mut Window, &mut App) -> ScrollAreaScrollbar>;

/// Presentation ranges never allocate one animation state per data row.
#[derive(Clone, Debug)]
struct RowSpan { range: std::ops::Range<usize>, height: f32, opacity: f32, interactive: bool }
#[derive(Clone, Default, Debug)]
struct DisplayRows { spans: Vec<RowSpan>, count: usize }
impl DisplayRows {
    fn push(&mut self, span: RowSpan) {
        if span.range.is_empty() || span.height <= 0. { return; }
        self.count += span.range.len(); self.spans.push(span);
    }
    fn full(count: usize, height: f32) -> Self {
        let mut rows=Self::default(); rows.push(RowSpan{range:0..count,height,opacity:1.,interactive:true}); rows
    }
    fn row(&self, mut index: usize) -> (usize, &RowSpan) {
        for span in &self.spans {if index<span.range.len(){return(span.range.start+index,span);}index-=span.range.len();}
        panic!("Tree display index exceeds {} rows",self.count);
    }
    fn index_of(&self, base: usize) -> Option<usize> {
        let mut count=0;for span in &self.spans{if span.range.contains(&base){return Some(count+base-span.range.start);}count+=span.range.len();}None
    }
    fn height(&self) -> f32 {self.spans.iter().map(|span|span.height*span.range.len() as f32).sum()}
    fn slice(&self,range:std::ops::Range<usize>) -> Self {
        let mut rows=Self::default();for span in &self.spans{let start=span.range.start.max(range.start);let end=span.range.end.min(range.end);if start<end{let mut part=span.clone();part.range=start..end;rows.push(part);}}rows
    }
    fn clip(&mut self,height:f32) {
        let mut remaining=height.max(0.);let mut rows=Self::default();
        for span in &self.spans {
            let count=((remaining/span.height).floor().max(0.) as usize).min(span.range.len());
            if count>0{let mut part=span.clone();part.range.end=part.range.start+count;rows.push(part);remaining-=span.height*count as f32;}
            if count<span.range.len(){if remaining>0.{let mut part=span.clone();part.range=span.range.start+count..span.range.start+count+1;part.height=remaining;rows.push(part);}break;}
        }*self=rows;
    }
    fn limit(&self,range:std::ops::Range<usize>,height:f32,opacity:f32,interactive:bool)->Self{
        let mut rows=self.slice(0..range.start);let mut children=self.slice(range.clone());children.clip(height);
        for mut span in children.spans{span.opacity*=opacity;span.interactive&=interactive;rows.push(span);}
        for span in self.slice(range.end..usize::MAX).spans{rows.push(span);}rows
    }
    fn common_prefix(&self,other:&Self)->usize{
        let(mut a,mut b,mut ai,mut bi,mut count)=(0,0,0,0,0);
        while a<self.spans.len()&&b<other.spans.len(){let left=&self.spans[a];let right=&other.spans[b];if left.range.start+ai!=right.range.start+bi||left.height!=right.height{break;}
            let n=(left.range.len()-ai).min(right.range.len()-bi);count+=n;ai+=n;bi+=n;if ai==left.range.len(){a+=1;ai=0;}if bi==right.range.len(){b+=1;bi=0;}}
        count
    }
    fn common_suffix(&self,other:&Self,limit:usize)->usize{
        let(mut a,mut b,mut ai,mut bi,mut count)=(self.spans.len(),other.spans.len(),0,0,0);
        while a>0&&b>0&&count<limit{let left=&self.spans[a-1];let right=&other.spans[b-1];if left.range.end-ai!=right.range.end-bi||left.height!=right.height{break;}
            let n=(left.range.len()-ai).min(right.range.len()-bi).min(limit-count);count+=n;ai+=n;bi+=n;if ai==left.range.len(){a-=1;ai=0;}if bi==right.range.len(){b-=1;bi=0;}}
        count
    }
}

#[derive(Clone)]
struct Presentation { style: StyleRefinement, projection: Projection, behind: Option<ListLayer>, above: Option<ListLayer>, row: RowRenderer, row_height: Pixels, list: StyleRefinement, scrollbar: Option<BarRenderer>, fade: Option<ScrollFade>, label: SharedString, disabled: bool, branch_enter: PanelTransition, branch_exit: PanelTransition, branch_fade: Option<PopupFade> }
impl PartialEq for Presentation {
    fn eq(&self, other: &Self) -> bool {
        self.style == other.style && Rc::ptr_eq(&self.projection,&other.projection) && match (&self.behind, &other.behind) { (None,None)=>true,(Some(a),Some(b))=>Rc::ptr_eq(a,b),_=>false } && match (&self.above, &other.above) { (None,None)=>true,(Some(a),Some(b))=>Rc::ptr_eq(a,b),_=>false } && Rc::ptr_eq(&self.row, &other.row) && self.row_height == other.row_height && self.list == other.list && self.fade == other.fade && self.label == other.label && self.disabled == other.disabled && match (&self.scrollbar, &other.scrollbar) { (None,None) => true, (Some(a),Some(b)) => Rc::ptr_eq(a,b), _ => false }
    }
}
gpui::actions!(kinu_tree, [Up, Down, Left, Right, First, Last, Confirm]);
struct Bindings;
impl Global for Bindings {}
fn bind(cx: &mut App) {
    if cx.has_global::<Bindings>() { return; }
    cx.bind_keys([KeyBinding::new("up", Up, Some("KinuTree")), KeyBinding::new("down", Down, Some("KinuTree")), KeyBinding::new("left", Left, Some("KinuTree")), KeyBinding::new("right", Right, Some("KinuTree")), KeyBinding::new("home", First, Some("KinuTree")), KeyBinding::new("end", Last, Some("KinuTree")), KeyBinding::new("enter", Confirm, Some("KinuTree")), KeyBinding::new("space", Confirm, Some("KinuTree"))]);
    cx.set_global(Bindings);
}
/// Retain one entity between renders. Data changes rebuild the visible index, never row painting.
pub struct TreeState {
    visual: Rc<RefCell<Visual>>, roots: Vec<Rc<TreeItem>>, nodes: HashMap<SharedString, Rc<TreeItem>>, parents: HashMap<SharedString, SharedString>,
    entries: Rc<Vec<TreeEntry>>, indices: HashMap<SharedString, usize>, expanded: HashSet<SharedString>, selected: Option<SharedString>, right_clicked: Option<SharedString>, focus: FocusHandle, scroll: ListState,
    paint_entries: Rc<Vec<TreeEntry>>, paint_indices: HashMap<SharedString,usize>, branches: Vec<BranchRange>, motion: HashMap<SharedString,BranchMotion>, display: Rc<DisplayRows>,
    pending_scroll: RefCell<Option<(SharedString,gpui::ScrollStrategy)>>, anchor: Option<(SharedString,Pixels)>, row_height: Pixels,
}
struct BranchMotion { height: PanelMotion, fade: BranchOpacity }
struct BranchRange { id: SharedString, range: std::ops::Range<usize> }
impl EventEmitter<TreeEvent> for TreeState {}
impl Focusable for TreeState { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }
fn index_nodes(roots: &[Rc<TreeItem>]) -> Result<(HashMap<SharedString,Rc<TreeItem>>,HashMap<SharedString,SharedString>),TreeError> {
    let mut nodes = HashMap::new(); let mut parents = HashMap::new();
    let mut stack = roots.iter().rev().map(|item| (item.clone(),None)).collect::<Vec<_>>();
    while let Some((item,parent)) = stack.pop() {
        if item.id.is_empty() { return Err(TreeError::EmptyId); }
        if nodes.insert(item.id.clone(),item.clone()).is_some() { return Err(TreeError::DuplicateId(item.id.clone())); }
        if let Some(parent) = parent { parents.insert(item.id.clone(),parent); }
        stack.extend(item.children.iter().rev().map(|child| (child.clone(),Some(item.id.clone()))));
    }
    Ok((nodes,parents))
}
impl TreeState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        bind(cx); Self { visual: Rc::default(), roots: Vec::new(), nodes: HashMap::new(), parents: HashMap::new(), entries: Rc::default(), indices: HashMap::new(), expanded: HashSet::new(), selected: None, right_clicked: None, focus: cx.focus_handle(), scroll: ListState::new(0,ListAlignment::Top,px(0.)).with_uniform_item_height(px(28.)), paint_entries:Rc::default(),paint_indices:HashMap::new(),branches:Vec::new(),motion:HashMap::new(),display:Rc::default(),pending_scroll:RefCell::new(None),anchor:None,row_height:px(28.) }
    }
    pub fn set_items(&mut self, items: Vec<TreeItem>, cx: &mut Context<Self>) -> Result<(),TreeError> {
        let roots = items.into_iter().map(Rc::new).collect::<Vec<_>>(); let (nodes,parents) = index_nodes(&roots)?;
        let expanded = nodes.values().filter(|item| item.folder && item.expanded).map(|item| item.id.clone()).collect();
        self.motion.clear(); self.roots=roots; self.nodes=nodes; self.parents=parents; self.expanded=expanded; self.selected=None; self.right_clicked=None; self.rebuild(); cx.notify(); Ok(())
    }
    pub fn entries(&self) -> &[TreeEntry] { &self.entries }
    pub fn entry(&self,index:usize) -> Option<&TreeEntry> { self.entries.get(index) }
    pub fn index_of(&self,id:&str) -> Option<usize> { self.indices.get(id).copied() }
    pub fn selected_index(&self) -> Option<usize> { self.selected.as_ref().and_then(|id| self.index_of(id)) }
    pub fn selected_item(&self) -> Option<&TreeItem> { self.selected.as_ref().and_then(|id| self.nodes.get(id)).map(Rc::as_ref) }
    pub fn selected_entry(&self) -> Option<&TreeEntry> { self.selected_index().and_then(|ix| self.entry(ix)) }
    pub fn scroll_handle(&self) -> &ListState { &self.scroll }
    pub fn is_expanded(&self,id:&str) -> bool { self.expanded.contains(id) }
    fn rebuild(&mut self) {
        let mut entries=Vec::new(); let mut stack=self.roots.iter().enumerate().rev().map(|(ix,item)| (item.clone(),0,None,ix+1,self.roots.len(),false)).collect::<Vec<_>>();
        while let Some((item,depth,parent,position,siblings,inherited_disabled))=stack.pop() {
            let expanded=self.expanded.contains(&item.id); let disabled=item.disabled||inherited_disabled;
            if expanded { stack.extend(item.children.iter().enumerate().rev().map(|(ix,child)| (child.clone(),depth+1,Some(item.id.clone()),ix+1,item.children.len(),disabled))); }
            entries.push(TreeEntry {item,depth,parent,position,siblings,expanded,disabled});
        }
        self.indices=entries.iter().enumerate().map(|(ix,e)|(e.item.id.clone(),ix)).collect(); self.entries=Rc::new(entries);
        self.rebuild_paint();
    }
    fn rebuild_paint(&mut self) {
        if self.anchor.is_none() && self.display.count > 0 {
            let top=self.scroll.logical_scroll_top();
            if top.item_ix < self.display.count {
                let base=self.display.row(top.item_ix).0;
                self.anchor=Some((self.paint_entries[base].item.id.clone(),top.offset_in_item));
            }
        }
        let mut entries=Vec::new();
        let mut stack=self.roots.iter().enumerate().rev().map(|(ix,item)|(item.clone(),0,None,ix+1,self.roots.len(),false)).collect::<Vec<_>>();
        while let Some((item,depth,parent,position,siblings,inherited_disabled))=stack.pop() {
            let expanded=self.expanded.contains(&item.id); let disabled=item.disabled||inherited_disabled;
            if expanded || self.motion.contains_key(&item.id) {
                stack.extend(item.children.iter().enumerate().rev().map(|(ix,child)|(child.clone(),depth+1,Some(item.id.clone()),ix+1,item.children.len(),disabled)));
            }
            entries.push(TreeEntry{item,depth,parent,position,siblings,expanded,disabled});
        }
        self.paint_indices=entries.iter().enumerate().map(|(ix,row)|(row.item.id.clone(),ix)).collect();
        let mut ends=vec![entries.len();entries.len()]; let mut parents:Vec<usize>=Vec::new();
        for (ix,row) in entries.iter().enumerate() {
            while parents.last().is_some_and(|parent|entries[*parent].depth>=row.depth) { ends[parents.pop().unwrap()]=ix; }
            parents.push(ix);
        }
        self.branches=self.motion.keys().filter_map(|id|self.paint_indices.get(id).map(|ix|BranchRange{id:id.clone(),range:ix+1..ends[*ix]})).collect();
        self.branches.sort_by_key(|branch|std::cmp::Reverse(branch.range.start));
        self.paint_entries=Rc::new(entries);
        self.scroll.reset_with_uniform_height(0,self.row_height); self.display=Rc::default();
    }
    fn project_rows(&mut self, config:&Presentation, reduced:bool, now:Instant) -> DisplayRows {
        let mut rows=DisplayRows::full(self.paint_entries.len(),f32::from(config.row_height));
        // Innermost branches measure first. A settled ancestor snaps to its new
        // natural height, exactly as CollapsiblePanel does for nested content.
        for branch in &self.branches {
            let open=self.expanded.contains(&branch.id);
            let state=self.motion.get_mut(&branch.id).expect("Indexed tree disclosure motion");
            let transition=if reduced{PanelTransition::Instant}else if open{config.branch_enter}else{config.branch_exit};
            state.height.measure(gpui::size(px(0.),px(rows.slice(branch.range.clone()).height())),transition,now);
            state.height.target(open,transition,now);
            state.fade.update(open,config.branch_fade.as_ref(),reduced,now);
            rows=rows.limit(branch.range.clone(),f32::from(state.height.sample(now).visible_height),state.fade.sample(now,reduced),open);
        }
        rows
    }
    fn update_display(&mut self,next:DisplayRows) {
        let prefix=self.display.common_prefix(&next);
        let suffix=self.display.common_suffix(&next,self.display.count.min(next.count)-prefix);
        if prefix+suffix!=self.display.count || prefix+suffix!=next.count {
            self.scroll.splice(prefix..self.display.count-suffix,next.count-prefix-suffix);
        }
        self.display=Rc::new(next);
        if let Some((mut id,offset))=self.anchor.take() {
            loop {
                if let Some(index)=self.paint_indices.get(&id).and_then(|base|self.display.index_of(*base)) {
                    self.scroll.scroll_to(gpui::ListOffset{item_ix:index,offset_in_item:offset}); break;
                }
                let Some(parent)=self.parents.get(&id) else { break; }; id=parent.clone();
            }
        }
    }
    fn apply_pending_scroll(&mut self) {
        let Some((id,strategy))=self.pending_scroll.take() else{return};
        // A reveal requested during disclosure motion must remain valid as
        // later frames insert or remove rows before its target.
        if !self.motion.is_empty() { *self.pending_scroll.borrow_mut()=Some((id.clone(),strategy)); }
        let Some(index)=self.paint_indices.get(&id).and_then(|base|self.display.index_of(*base)) else{return};
        let available=(self.scroll.viewport_bounds().size.height-self.row_height).max(px(0.));
        match strategy {
            gpui::ScrollStrategy::Nearest=>self.scroll.scroll_to_reveal_item(index),
            gpui::ScrollStrategy::Top=>self.scroll.scroll_to(gpui::ListOffset{item_ix:index,offset_in_item:px(0.)}),
            gpui::ScrollStrategy::Center=>self.scroll.scroll_to(gpui::ListOffset{item_ix:index,offset_in_item:-available/2.}),
            gpui::ScrollStrategy::Bottom=>self.scroll.scroll_to(gpui::ListOffset{item_ix:index,offset_in_item:-available}),
        }
    }
    fn enabled_node(&self,id:&SharedString) -> Result<(),TreeError> {
        let mut current=Some(id);
        while let Some(key)=current { let node=self.nodes.get(key).ok_or_else(||TreeError::UnknownId(key.clone()))?; if node.disabled { return Err(TreeError::Disabled(id.clone())); } current=self.parents.get(key); }
        Ok(())
    }
    pub fn set_expanded(&mut self,id:&SharedString,expanded:bool,cx:&mut Context<Self>) -> Result<(),TreeError> {
        self.enabled_node(id)?;
        if !self.nodes[id].folder { return Err(TreeError::NotFolder(id.clone())); }
        if expanded==self.expanded.contains(id) { return Ok(()); }
        if !self.motion.contains_key(id) {
            let mut height=PanelMotion::new(!expanded);
            if let Some(start)=self.paint_indices.get(id) {
                let depth=self.paint_entries[*start].depth;
                let end=self.paint_entries.iter().enumerate().skip(start+1).find(|(_,entry)|entry.depth<=depth).map_or(self.paint_entries.len(),|(ix,_)|ix);
                height.measure(gpui::size(px(0.),px(self.display.slice(start+1..end).height())),PanelTransition::Instant,Instant::now());
            }
            self.motion.insert(id.clone(),BranchMotion{height,fade:BranchOpacity::new(!expanded)});
        }
        if expanded { self.expanded.insert(id.clone()); } else { self.expanded.remove(id); }
        if !expanded { let mut current=self.selected.as_ref(); while let Some(key)=current { if key==id { if self.selected.as_ref()!=Some(id) { self.selected=Some(id.clone()); cx.emit(TreeEvent::Selected(self.selected.clone())); } break; } current=self.parents.get(key); } }
        self.rebuild(); self.right_clicked=None; cx.emit(if expanded {TreeEvent::Expanded(id.clone())} else {TreeEvent::Collapsed(id.clone())}); cx.notify(); Ok(())
    }
    pub fn reveal_item(&mut self,id:&SharedString,strategy:gpui::ScrollStrategy,cx:&mut Context<Self>) -> Result<(),TreeError> {
        self.enabled_node(id)?; let mut ancestors=Vec::new(); let mut current=self.parents.get(id);
        while let Some(key)=current { ancestors.push(key.clone()); current=self.parents.get(key); }
        let mut changed=false; for ancestor in ancestors.into_iter().rev() { if self.expanded.insert(ancestor.clone()) { changed=true; cx.emit(TreeEvent::Expanded(ancestor)); } }
        // Explicit keyboard/programmatic reveal exposes its target immediately.
        let mut parent=self.parents.get(id);
        while let Some(key)=parent {changed|=self.motion.remove(key).is_some();parent=self.parents.get(key);}
        if changed { self.rebuild(); }
        *self.pending_scroll.borrow_mut()=Some((id.clone(),strategy)); cx.notify(); Ok(())
    }
    pub fn set_selected_item(&mut self,id:Option<&SharedString>,cx:&mut Context<Self>) -> Result<(),TreeError> {
        if let Some(id)=id { self.reveal_item(id,gpui::ScrollStrategy::Nearest,cx)?; }
        let selected=id.cloned(); if selected!=self.selected { self.selected=selected.clone(); cx.emit(TreeEvent::Selected(selected)); cx.notify(); } Ok(())
    }
    pub fn set_selected_index(&mut self,index:Option<usize>,cx:&mut Context<Self>) -> Result<(),TreeError> {
        let id=match index { Some(ix)=>Some(self.entries.get(ix).ok_or(TreeError::InvalidIndex(ix))?.item.id.clone()),None=>None }; self.set_selected_item(id.as_ref(),cx)
    }
    pub fn scroll_to_item(&self,index:usize,strategy:gpui::ScrollStrategy) -> Result<(),TreeError> {let id=self.entries.get(index).ok_or(TreeError::InvalidIndex(index))?.item.id.clone();*self.pending_scroll.borrow_mut()=Some((id,strategy));Ok(())}
    pub fn focus(&self,window:&mut Window,cx:&mut App) { self.focus.focus(window,cx); }
    /// Replaces children atomically without fake loading rows or changing a folder into a file.
    pub fn set_children(&mut self,id:&SharedString,children:Vec<TreeItem>,cx:&mut Context<Self>) -> Result<(),TreeError> {
        let item=self.nodes.get(id).ok_or_else(||TreeError::UnknownId(id.clone()))?; if !item.folder { return Err(TreeError::NotFolder(id.clone())); }
        fn replace(item:&Rc<TreeItem>,id:&SharedString,children:&[Rc<TreeItem>]) -> Rc<TreeItem> {
            if &item.id==id { let mut next=(**item).clone(); next.children=children.to_vec(); return Rc::new(next); }
            if item.children.is_empty() { return item.clone(); }
            let next_children=item.children.iter().map(|child|replace(child,id,children)).collect::<Vec<_>>();
            if next_children.iter().zip(&item.children).all(|(a,b)|Rc::ptr_eq(a,b)) {item.clone()} else {let mut next=(**item).clone();next.children=next_children;Rc::new(next)}
        }
        let children=children.into_iter().map(Rc::new).collect::<Vec<_>>(); let roots=self.roots.iter().map(|item|replace(item,id,&children)).collect::<Vec<_>>(); let (nodes,parents)=index_nodes(&roots)?;
        for item in nodes.values() { if !self.nodes.contains_key(&item.id) && item.expanded { self.expanded.insert(item.id.clone()); } }
        self.expanded.retain(|key|nodes.contains_key(key)); self.motion.retain(|key,_|nodes.contains_key(key)); self.selected=self.selected.take().filter(|key|nodes.contains_key(key)); self.right_clicked=None;
        self.roots=roots;self.nodes=nodes;self.parents=parents;self.rebuild();cx.notify();Ok(())
    }
    fn move_to(&mut self,index:Option<usize>,cx:&mut Context<Self>) { if let Some(ix)=index { let id=self.entries[ix].item.id.clone(); self.set_selected_item(Some(&id),cx).expect("Visible enabled tree entry"); } }
    fn up(&mut self,_:&Up,_:&mut Window,cx:&mut Context<Self>) { let end=self.selected_index().unwrap_or(self.entries.len()); let target=(0..end).rev().find(|ix|!self.entries[*ix].disabled);self.move_to(target,cx); }
    fn down(&mut self,_:&Down,_:&mut Window,cx:&mut Context<Self>) { let start=self.selected_index().map_or(0,|ix|ix+1);let target=(start..self.entries.len()).find(|ix|!self.entries[*ix].disabled);self.move_to(target,cx); }
    fn first(&mut self,_:&First,_:&mut Window,cx:&mut Context<Self>) {let target=self.entries.iter().position(|entry|!entry.disabled);self.move_to(target,cx);}
    fn last(&mut self,_:&Last,_:&mut Window,cx:&mut Context<Self>) {let target=self.entries.iter().rposition(|entry|!entry.disabled);self.move_to(target,cx);}
    fn left(&mut self,_:&Left,_:&mut Window,cx:&mut Context<Self>) {
        let Some(entry)=self.selected_entry().cloned() else{return};
        if entry.is_folder()&&entry.expanded {self.set_expanded(&entry.item.id,false,cx).expect("Enabled selected folder");} else if let Some(parent)=entry.parent {self.set_selected_item(Some(&parent),cx).expect("Enabled parent");}
    }
    fn right(&mut self,_:&Right,_:&mut Window,cx:&mut Context<Self>) {
        let Some(entry)=self.selected_entry().cloned() else{return};
        if entry.is_folder() { if !entry.expanded {self.set_expanded(&entry.item.id,true,cx).expect("Enabled selected folder");} else {let target=self.selected_index().and_then(|ix|self.entries.iter().enumerate().skip(ix+1).take_while(|(_,next)|next.depth>entry.depth).find(|(_,next)|next.depth==entry.depth+1&&!next.disabled).map(|(ix,_)|ix));self.move_to(target,cx);} }
    }
    fn confirm(&mut self,_:&Confirm,_:&mut Window,cx:&mut Context<Self>) {if let Some(entry)=self.selected_entry().cloned(){if entry.is_folder(){self.set_expanded(&entry.item.id,!entry.expanded,cx).expect("Enabled selected folder");}else{cx.emit(TreeEvent::Activated(entry.item.id.clone()));}}}
}
/// Row content is caller-owned; selection, hierarchy and input stay in the primitive.
#[derive(IntoElement)]
pub struct Tree {state:Entity<TreeState>,presentation:Presentation}
impl Tree {
    pub fn new(state:&Entity<TreeState>) -> Self {Self {state:state.clone(),presentation:Presentation {style:StyleRefinement::default(),projection:Rc::new(|facts|facts.pointer_position.and_then(|pointer|facts.rows.iter().find(|row|row.enabled&&row.bounds.contains(&pointer)).map(|row|row.id.clone()))),behind:None,above:None,row:Rc::new(|_,entry,_,_,_|div().child(entry.item.label.clone()).into_any_element()),row_height:px(28.),list:StyleRefinement::default(),scrollbar:None,fade:None,label:"Tree".into(),disabled:false,branch_enter:PanelTransition::Instant,branch_exit:PanelTransition::Instant,branch_fade:None}}}
    /// Reuses the disclosure height motion used by Collapsible and Sidebar.
    pub fn branch_transition(mut self,transition:PanelTransition)->Self{self.presentation.branch_enter=transition;self}
    pub fn branch_exit_transition(mut self,transition:PanelTransition)->Self{self.presentation.branch_exit=transition;self}
    pub fn branch_fade(mut self,fade:PopupFade)->Self{self.presentation.branch_fade=Some(fade);self}
    pub fn item(mut self,render:impl Fn(usize,&TreeEntry,TreeRowFacts,&mut Window,&mut App)->AnyElement+'static)->Self{self.presentation.row=Rc::new(render);self}
    /// Maps the measured pointer to a decorative target without changing native selection.
    pub fn decorative_active_row(mut self, project:impl Fn(&TreeListFacts)->Option<gpui::ElementId>+'static)->Self {self.presentation.projection=Rc::new(project);self}
    /// Supplies inert, measured decoration below the native rows.
    pub fn list_background(mut self, render: impl Fn(&TreeListFacts,&mut Window,&mut App)->AnyElement+'static)->Self {self.presentation.behind=Some(Rc::new(render));self}
    pub fn list_foreground(mut self, render: impl Fn(&TreeListFacts,&mut Window,&mut App)->AnyElement+'static)->Self {self.presentation.above=Some(Rc::new(render));self}
    pub fn row_height(mut self,height:Pixels)->Self{assert!(height>px(0.),"Tree row height must be positive");self.presentation.row_height=height;self}
    pub fn list_style(mut self,style:StyleRefinement)->Self{self.presentation.list=style;self}
    pub fn scrollbar(mut self,render:impl Fn(&mut Window,&mut App)->ScrollAreaScrollbar+'static)->Self{self.presentation.scrollbar=Some(Rc::new(render));self}
    pub fn scroll_fade(mut self,fade:ScrollFade)->Self{self.presentation.fade=Some(fade);self}
    pub fn accessibility_label(mut self,label:impl Into<SharedString>)->Self{self.presentation.label=label.into();self}
    pub fn disabled(mut self,disabled:bool)->Self{self.presentation.disabled=disabled;self}
}
impl Styled for Tree {fn style(&mut self)->&mut StyleRefinement{&mut self.presentation.style}}
impl RenderOnce for Tree {
    fn render(self,_:&mut Window,_:&mut App)->impl IntoElement {ElementContextScope::new(self.presentation,self.state)}
}
impl Render for TreeState {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
        let config=window.element_context::<Presentation>().cloned().expect("Tree presentation scope");
        let now=Instant::now();let reduced=cx.reduce_motion();
        if self.row_height!=config.row_height {self.row_height=config.row_height;self.rebuild_paint();}
        let next=self.project_rows(&config,reduced,now);self.update_display(next);
        let finished=self.motion.iter().filter(|(_,state)|matches!(state.height.sample(now).phase,PanelPhase::Open|PanelPhase::Closed)&&!state.fade.animating(now)).map(|(id,_)|id.clone()).collect::<Vec<_>>();
        let closed=finished.iter().any(|id|!self.expanded.contains(id));
        for id in finished {self.motion.remove(&id);}
        if closed {self.rebuild_paint();let next=self.project_rows(&config,reduced,now);self.update_display(next);}else{self.branches.retain(|branch|self.motion.contains_key(&branch.id));}
        if !self.motion.is_empty(){window.request_animation_frame();cx.notify();}
        self.apply_pending_scroll();self.visual.borrow_mut().rows.clear();
        let entries=self.paint_entries.clone();let display=self.display.clone();let render=config.row.clone();let selected=self.selected.clone();let right_clicked=self.right_clicked.clone();let focused=self.focus.is_focused(window);let focus=self.focus.clone();let owner=cx.entity().downgrade();let disabled=config.disabled;let height=config.row_height;
        let ax_owner:SharedString=format!("kinu-tree-{}",cx.entity_id()).into();
        let hovered=self.visual.borrow().projected.clone();let visual=self.visual.clone();
        let controller=ScrollViewport::for_list("tree-scroll".into(),self.scroll.clone(),window,cx);
        let list=gpui::list(self.scroll.clone(),move|ix,window,cx|{
            let (base,span)=display.row(ix);let entry=&entries[base];let active=span.interactive;let selected=active&&selected.as_ref()==Some(&entry.item.id);let facts=TreeRowFacts{selected,right_clicked:right_clicked.as_ref()==Some(&entry.item.id),focused,hovered:hovered.as_ref()==Some(&gpui::ElementId::from(entry.item.id.clone()))};let is_disabled=disabled||entry.disabled||!active;let id=entry.item.id.clone();let click_id=id.clone();let clicked=owner.clone();let activated=owner.clone();let leaf_id=id.clone();let context=owner.clone();let focus=focus.clone();
            let mut row=div().id(id.clone()).role(gpui::Role::TreeItem).aria_label(entry.item.label.clone()).aria_level(entry.depth+1).aria_position_in_set(entry.position).aria_size_of_set(entry.siblings).aria_selected(selected).aria_disabled(is_disabled).h(height).w_full().min_w_0().child(render(base,entry,facts,window,cx));
            if entry.is_folder(){row=row.aria_expanded(entry.expanded);}
            if selected {row=row.aria_active_descendant();}
            if !is_disabled {
                row=row.on_mouse_down(MouseButton::Left,move|_,window,cx|{focus.focus(window,cx);if let Some(owner)=clicked.upgrade(){owner.update(cx,|state,cx|{state.set_selected_item(Some(&click_id),cx).expect("Rendered tree entry");if state.nodes[&click_id].folder{state.set_expanded(&click_id,!state.is_expanded(&click_id),cx).expect("Enabled rendered folder");}});}})
                .on_click(move |event, window, cx| { if let Some(owner)=activated.upgrade() { owner.update(cx, |state,cx| {
                    if event.is_keyboard() {
                        state.focus.focus(window,cx);
                        state.set_selected_item(Some(&leaf_id),cx).expect("Enabled accessible entry");
                        if state.nodes[&leaf_id].folder { state.set_expanded(&leaf_id,!state.is_expanded(&leaf_id),cx).expect("Enabled accessible folder"); }
                    }
                    if !state.nodes[&leaf_id].folder { cx.emit(TreeEvent::Activated(leaf_id.clone())); }
                }); } })
                .on_mouse_down(MouseButton::Right,move|_,_,cx|{if let Some(owner)=context.upgrade(){owner.update(cx,|state,cx|{state.right_clicked=Some(id.clone());cx.emit(TreeEvent::ContextRequested(id.clone()));cx.notify();});}});
            }
            let geometry=visual.clone();let row_id=entry.item.id.clone();let actual_height=px(span.height);let alpha=span.opacity;
            div().id((gpui::ElementId::from(entry.item.id.clone()),"tree-row-clip")).h(actual_height).w_full().overflow_hidden().opacity(alpha)
                .child(PanelElement{element:row.into_any_element(),open:active})
                .on_children_prepainted(move|bounds,window,_|{if let Some(bounds)=bounds.first(){let mut bounds=window.element_to_window(*bounds);bounds.size.height=actual_height;
                    geometry.borrow_mut().rows.push(TreeVisibleRow{id:row_id.clone().into(),bounds,enabled:!is_disabled});
                }}).into_any_element()
        }).w_full().h_full().map(|mut list| {list.style().refine(&config.list);list});
        let list=controller.bind_list(list);
        let mut area=controller.presentation(list);
        if let Some(bar)=config.scrollbar{area=area.scrollbar(bar(window,cx));}if let Some(fade)=config.fade{area=area.scroll_fade(fade);}
        let mut root=div().id(ax_owner).role(gpui::Role::Tree).aria_label(config.label).aria_disabled(disabled).key_context("KinuTree").track_focus(&self.focus.clone().tab_stop(!disabled)).relative().size_full().min_w_0().child(area);
        if !disabled {root=root.on_action(cx.listener(Self::up)).on_action(cx.listener(Self::down)).on_action(cx.listener(Self::left)).on_action(cx.listener(Self::right)).on_action(cx.listener(Self::first)).on_action(cx.listener(Self::last)).on_action(cx.listener(Self::confirm));}
        let moving=cx.entity().downgrade();let leaving=moving.clone();let moving_projection=config.projection.clone();let leaving_projection=moving_projection.clone();
        root=root.on_mouse_move(move|event,_,cx|{if let Some(owner)=moving.upgrade(){owner.update(cx,|state,cx|{
                let mut visual=state.visual.borrow_mut();visual.pointer=Some(event.position);if visual.project(&moving_projection){cx.notify();}
            });}})
            .on_hover(move|over,window,cx|{if let Some(owner)=leaving.upgrade(){owner.update(cx,|state,cx|{
                let mut visual=state.visual.borrow_mut();visual.pointer=over.then(||window.mouse_position());if visual.project(&leaving_projection){cx.notify();}
            });}});
        root.style().refine(&config.style);
        let visual=self.visual.clone();let selected=self.selected.clone();let focus=self.focus.clone();let changed=cx.entity().downgrade();let projection=config.projection;
        crate::popup::PresentationLayers {
            clip:crate::popup::PresentationLayerClip::Viewport,child:root.into_any_element(),behind:config.behind,above:config.above,
            snapshot:Rc::new(move|bounds,window,cx|{
                let mut visual=visual.borrow_mut();visual.bounds=bounds;
                if visual.project(&projection){if let Some(owner)=changed.upgrade(){owner.update(cx,|_,cx|cx.notify());}}
                visual.facts(selected.clone().map(Into::into),focus.is_focused(window)&&window.last_input_was_keyboard())
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, TestAppContext};
    use crate::test_support::{draw,key};
    #[test]
    fn branch_projection_clips_natural_rows_without_expanding_ten_thousand_nodes() {
        let mut rows = DisplayRows::default();
        rows.push(RowSpan { range: 1..10_001, height: 24., opacity: 1., interactive: true });
        rows.clip(61.);
        assert_eq!(rows.count, 3);
        assert_eq!(rows.spans.len(), 2);
        assert_eq!(rows.height(), 61.);
        assert_eq!(rows.row(2).0, 3);
        assert_eq!(rows.row(2).1.height, 13.);
        assert_eq!(rows.index_of(3), Some(2));
        assert_eq!(rows.index_of(4), None);
        rows.clip(0.);
        assert_eq!(rows.count, 0);
    }
    #[test]
    fn disclosure_height_reuses_sidebar_motion_and_reverses_from_current_position() {
        use crate::collapsible::PanelMotion;
        use crate::{PanelPhase, PanelTransition};
        use std::time::{Duration, Instant};
        let now = Instant::now();
        let transition = PanelTransition::Timed(Duration::from_millis(160));
        let mut motion = PanelMotion::new(false);
        motion.measure(gpui::size(px(320.), px(240.)), transition, now);
        motion.target(true, transition, now);
        let midway = now + Duration::from_millis(80);
        let value = motion.sample(midway).visible_height;
        assert!(value > px(0.) && value < px(240.));
        motion.target(false, transition, midway);
        assert_eq!(motion.sample(midway).visible_height, value);
        assert_eq!(motion.sample(midway).phase, PanelPhase::Closing);
        assert_eq!(motion.sample(now + Duration::from_secs(1)).visible_height, px(0.));
    }
    #[gpui::test]
    fn opening_a_previously_closed_branch_starts_at_zero_and_grows_over_time(cx:&mut TestAppContext) {
        let state=cx.new(|cx|{
            let mut state=TreeState::new(cx);
            state.set_items(vec![TreeItem::new("dir","Folder").children([
                TreeItem::new("one","One"),TreeItem::new("two","Two"),
            ])],cx).unwrap();state
        });
        let config=Tree::new(&state).row_height(px(24.))
            .branch_transition(PanelTransition::Timed(std::time::Duration::from_millis(160))).presentation;
        state.update(cx,|state,cx|{
            state.set_expanded(&"dir".into(),true,cx).unwrap();
            let start=Instant::now();
            let initial=state.project_rows(&config,false,start);
            assert_eq!(initial.height(),24.,"Opening must not mount the full child height immediately");
            assert_eq!(state.motion["dir"].height.sample(start).phase,PanelPhase::Opening);
            let middle=state.project_rows(&config,false,start+std::time::Duration::from_millis(80));
            assert!(middle.height()>24. && middle.height()<72.,"Expected intermediate child height: {middle:?}");
            let final_rows=state.project_rows(&config,false,start+std::time::Duration::from_millis(200));
            assert_eq!(final_rows.height(),72.);
        });
    }
    #[test]
    fn nested_ranges_and_splices_preserve_rows_after_a_disclosure() {
        let full=DisplayRows::full(10_003,24.);
        let first=full.limit(1..10_001,61.,0.5,false);
        let next=full.limit(1..10_001,100.,0.6,true);
        assert_eq!(first.count,6);assert_eq!(first.spans.len(),4);
        assert_eq!(first.row(4).0,10_001);assert!(!first.row(2).1.interactive);
        assert!(first.row(5).1.interactive);
        let prefix=first.common_prefix(&next);
        let suffix=first.common_suffix(&next,first.count.min(next.count)-prefix);
        assert_eq!((prefix,suffix),(3,2));
        let nested=DisplayRows::full(12,24.).limit(3..7,30.,0.5,true).limit(1..10,100.,0.5,false);
        assert_eq!(nested.slice(1..10).height(),100.);
        assert_eq!(nested.row(3).1.opacity,0.25);
        assert_eq!(nested.row(nested.count-1).0,11);
    }
    struct MotionHarness {state:Entity<TreeState>, rendered:Rc<std::cell::Cell<usize>>}
    impl Render for MotionHarness {
        fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement {
            let count=self.rendered.clone();
            Tree::new(&self.state).row_height(px(24.))
                .branch_transition(PanelTransition::Timed(std::time::Duration::from_secs(1)))
                .branch_exit_transition(PanelTransition::Timed(std::time::Duration::from_secs(1)))
                .item(move|_,entry,_,_,_|{count.set(count.get()+1);div().child(entry.item.label.clone()).into_any_element()})
                .w(px(320.)).h(px(120.))
        }
    }
    #[gpui::test]
    fn closing_rows_are_inert_and_hidden_from_ax_until_their_motion_finishes(cx:&mut TestAppContext) {
        let (view,cx)=cx.add_window_view(|_,cx|MotionHarness {
            state:cx.new(|cx|{let mut state=TreeState::new(cx);state.set_items(vec![TreeItem::new("dir","Folder").expanded(true).child(TreeItem::new("child","Child")),TreeItem::new("after","After")],cx).unwrap();state}),
            rendered:Rc::default(),
        });
        draw(cx);let state=view.read_with(cx,|v,_|v.state.clone());
        cx.update(|window,cx|{let focus=state.read(cx).focus.clone();focus.focus(window,cx);window.simulate_a11y_activation().unwrap();});
        state.update(cx,|s,cx|s.set_expanded(&"dir".into(),false,cx).unwrap());draw(cx);
        assert_eq!(state.read_with(cx,|s,_|s.entries.len()),2);
        assert_eq!(state.read_with(cx,|s,_|s.paint_entries.len()),3);
        assert!(state.read_with(cx,|s,_|s.display.spans.iter().any(|span|!span.interactive)));
        let json=cx.update(|window,_|window.debug_a11y_tree_json().unwrap());
        let ax:gpui::private::serde_json::Value=gpui::private::serde_json::from_str(&json).unwrap();
        assert!(!ax["nodes"].as_object().unwrap().values().any(|node|node["aria"]["label"]=="Child"),"Exiting child must not remain accessible: {json}");
        key(cx,"home");key(cx,"down");
        assert_eq!(state.read_with(cx,|s,_|s.selected_item().unwrap().id.clone()),"after");
        state.update(cx,|s,cx|s.set_expanded(&"dir".into(),true,cx).unwrap());draw(cx);
        assert!(state.read_with(cx,|s,_|s.is_expanded("dir")));
    }
    #[gpui::test]
    fn a_large_animated_branch_still_generates_only_viewport_rows(cx:&mut TestAppContext) {
        let (view,cx)=cx.add_window_view(|_,cx|MotionHarness {
            state:cx.new(|cx|{let mut state=TreeState::new(cx);state.set_items(vec![TreeItem::new("dir","Folder").children((0..10000).map(|ix|TreeItem::new(format!("id-{ix}"),format!("File {ix}")))),TreeItem::new("after","After")],cx).unwrap();state}),
            rendered:Rc::default(),
        });draw(cx);
        let state=view.read_with(cx,|v,_|v.state.clone());
        state.update(cx,|s,cx|s.set_expanded(&"dir".into(),true,cx).unwrap());draw(cx);
        let opening=view.read_with(cx,|v,_|v.rendered.replace(0));
        assert!(opening<100,"Opening generated {opening} rows");
        assert!(state.read_with(cx,|s,_|s.display.spans.len())<=4);
        cx.update(|window,cx|{let focus=state.read(cx).focus.clone();focus.focus(window,cx);});key(cx,"end");draw(cx);
        assert_eq!(state.read_with(cx,|s,_|s.selected_item().unwrap().id.clone()),"after");
        assert!(view.read_with(cx,|v,_|v.rendered.get())<100);
        assert!(state.read_with(cx,|s,_|s.visual.borrow().rows.iter().any(|row|row.id==gpui::ElementId::from("after")&&s.visual.borrow().bounds.contains(&row.bounds.center()))),"End target must be visible while the branch is opening");
        let config=Tree::new(&state).row_height(px(24.))
            .branch_transition(PanelTransition::Timed(std::time::Duration::from_secs(1))).presentation;
        state.update(cx,|s,_|{
            let settled=s.project_rows(&config,false,Instant::now()+std::time::Duration::from_secs(2));
            s.update_display(settled);
        });
        draw(cx);
        assert!(state.read_with(cx,|s,_|s.scroll.scroll_px_offset_for_scrollbar().y)<px(-230000.));
    }
    #[gpui::test]
    fn reduced_motion_settles_tree_disclosures_and_keeps_no_animation_state(cx:&mut TestAppContext) {
        let (view,cx)=cx.add_window_view(|_,cx|MotionHarness {
            state:cx.new(|cx|{let mut state=TreeState::new(cx);state.set_items(vec![TreeItem::new("dir","Folder").expanded(true).child(TreeItem::new("child","Child"))],cx).unwrap();state}),
            rendered:Rc::default(),
        });draw(cx);
        let state=view.read_with(cx,|v,_|v.state.clone());
        cx.update(|_,cx|cx.set_reduce_motion(true));
        state.update(cx,|s,cx|s.set_expanded(&"dir".into(),false,cx).unwrap());draw(cx);
        assert_eq!(state.read_with(cx,|s,_|s.paint_entries.len()),1);
        assert!(state.read_with(cx,|s,_|s.motion.is_empty()));
        state.update(cx,|s,cx|s.set_expanded(&"dir".into(),true,cx).unwrap());draw(cx);
        assert_eq!(state.read_with(cx,|s,_|s.display.count),2);
        assert!(state.read_with(cx,|s,_|s.motion.is_empty()));
    }
    fn fixture() -> Vec<TreeItem> {vec![TreeItem::new("src","src").child(TreeItem::new("src/ui","ui").child(TreeItem::new("src/ui/a.rs","a.rs"))).child(TreeItem::new("src/b.rs","b.rs")),TreeItem::new("locked","Locked").disabled(true),TreeItem::new("readme","README.md")]}
    #[gpui::test]
    fn hidden_selection_reveals_ancestors_and_collapse_preserves_identity(cx:&mut TestAppContext) {
        let state=cx.new(TreeState::new);
        state.update(cx,|s,cx|{s.set_items(fixture(),cx).unwrap();s.set_selected_item(Some(&"src/ui/a.rs".into()),cx).unwrap();assert_eq!(s.entries.len(),6);assert_eq!(s.selected_index(),Some(2));s.set_expanded(&"src".into(),false,cx).unwrap();assert_eq!(s.selected_item().unwrap().id.as_str(),"src");assert_eq!(s.entries.len(),3);});
    }
    #[gpui::test]
    fn invalid_updates_are_atomic_and_empty_folders_accept_loaded_children(cx:&mut TestAppContext) {
        let state=cx.new(TreeState::new);state.update(cx,|s,cx|{s.set_items(vec![TreeItem::new("dir","dir").folder(true).expanded(true)],cx).unwrap();assert_eq!(s.set_children(&"dir".into(),vec![TreeItem::new("a","a"),TreeItem::new("a","duplicate")],cx),Err(TreeError::DuplicateId("a".into())));assert_eq!(s.entries.len(),1);s.set_children(&"dir".into(),vec![TreeItem::new("a","a")],cx).unwrap();assert_eq!(s.entries.len(),2);assert_eq!(s.entry(1).unwrap().parent_id().unwrap().as_str(),"dir");assert_eq!(s.set_items(vec![TreeItem::new("","empty")],cx),Err(TreeError::EmptyId));assert_eq!(s.entries.len(),2);});
    }
    struct Harness {state:Entity<TreeState>,rendered:Rc<std::cell::Cell<usize>>}
    impl Render for Harness {fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement {let count=self.rendered.clone();Tree::new(&self.state).row_height(px(24.)).item(move|_,e,_,_,_|{count.set(count.get()+1);div().child(e.item.label.clone()).into_any_element()}).w(px(320.)).h(px(120.))}}
    #[gpui::test]
    fn keyboard_navigation_skips_disabled_and_uses_parent_child_rules(cx:&mut TestAppContext){
        let (view,cx)=cx.add_window_view(|_,cx|Harness{state:cx.new(|cx|{let mut state=TreeState::new(cx);state.set_items(fixture(),cx).unwrap();state}),rendered:Rc::default()});draw(cx);let state=view.read_with(cx,|v,_|v.state.clone());cx.update(|window,cx|window.focus(&state.read(cx).focus.clone(),cx));
        key(cx,"down");assert_eq!(state.read_with(cx,|s,_|s.selected_item().unwrap().id.clone()),"src");key(cx,"right");key(cx,"right");assert_eq!(state.read_with(cx,|s,_|s.selected_item().unwrap().id.clone()),"src/ui");key(cx,"left");assert_eq!(state.read_with(cx,|s,_|s.selected_item().unwrap().id.clone()),"src");key(cx,"left");key(cx,"down");assert_eq!(state.read_with(cx,|s,_|s.selected_item().unwrap().id.clone()),"readme");key(cx,"home");assert_eq!(state.read_with(cx,|s,_|s.selected_index()),Some(0));
    }
    #[gpui::test]
    fn ten_thousand_items_render_only_the_viewport_and_last_item_is_reachable(cx:&mut TestAppContext){
        let (view,cx)=cx.add_window_view(|_,cx|Harness{state:cx.new(|cx|{let mut state=TreeState::new(cx);state.set_items((0..10_000).map(|ix|TreeItem::new(format!("id-{ix}"),format!("File {ix}"))).collect(),cx).unwrap();state}),rendered:Rc::default()});draw(cx);let count=view.read_with(cx,|v,_|v.rendered.get());assert!(count<100,"Rendered {count} rows for a five-row viewport");let state=view.read_with(cx,|v,_|v.state.clone());cx.update(|window,cx|window.focus(&state.read(cx).focus.clone(),cx));key(cx,"end");draw(cx);assert_eq!(state.read_with(cx,|s,_|s.selected_index()),Some(9999));assert!(state.read_with(cx,|s,_|s.scroll.scroll_px_offset_for_scrollbar().y) < px(-230_000.), "End must move the actual viewport to the last rows");
    }
    #[gpui::test]
    fn accessibility_exposes_tree_levels_expansion_selection_and_disabled_rows(cx:&mut TestAppContext) {
        let (view,cx)=cx.add_window_view(|_,cx|Harness{state:cx.new(|cx|{let mut state=TreeState::new(cx);state.set_items(fixture(),cx).unwrap();state}),rendered:Rc::default()});
        let state=view.read_with(cx,|v,_|v.state.clone());
        cx.update(|window,cx|window.focus(&state.read(cx).focus.clone(),cx));
        cx.update(|window,_|window.simulate_a11y_activation().expect("Activate tree AX"));
        key(cx,"down"); key(cx,"right"); draw(cx);
        let json=cx.update(|window,_|window.debug_a11y_tree_json().unwrap());
        let tree:gpui::private::serde_json::Value=gpui::private::serde_json::from_str(&json).unwrap();
        let nodes=tree["nodes"].as_object().unwrap();
        let root=nodes.values().find(|node|node["aria"]["role"]=="Tree").expect("Native tree role");
        assert_eq!(root["aria"]["label"],"Tree");
        let src=nodes.values().find(|node|node["aria"]["label"]=="src").unwrap();
        assert_eq!(src["aria"]["level"],1);
        assert_eq!(src["aria"]["position_in_set"],1);
        assert_eq!(src["aria"]["size_of_set"],3);
        assert_eq!(src["aria"]["expanded"],true);
        assert_eq!(src["aria"]["selected"],true);
        let ui=nodes.values().find(|node|node["aria"]["label"]=="ui").unwrap();
        assert_eq!(ui["aria"]["level"],2);
        let locked=nodes.values().find(|node|node["aria"]["label"]=="Locked").unwrap();
        assert_eq!(locked["aria"]["disabled"],true);
        assert!(!tree["active_descendant_focus"].is_null(),"Selected row must be the composite's active descendant: {json}");
        let src_id:u64=src["accesskit_id"].as_str().unwrap().parse().unwrap();
        cx.update(|window,cx|window.simulate_a11y_action(gpui::accesskit::ActionRequest {
            action:gpui::accesskit::Action::Click, target_tree:gpui::accesskit::TreeId::ROOT,
            target_node:gpui::accesskit::NodeId(src_id), data:None,
        },cx));
        draw(cx);
        assert!(!state.read_with(cx,|state,_|state.is_expanded("src")),"AX activation must collapse the selected folder");
        assert!(nodes.values().any(|node|node["aria"]["role"]=="TreeItem"&&node["aria"]["label"]=="src"),"{json}");
        assert!(json.contains("Private" ) || json.contains("Locked"),"Disabled rows must remain discoverable: {json}");
    }
    struct LayerHarness {
        state: Entity<TreeState>,
        facts: Rc<RefCell<Option<TreeListFacts>>>,
    }
    impl Render for LayerHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let facts = self.facts.clone();
            div().mt(px(30.)).child(Tree::new(&self.state).w(px(320.)).h(px(120.)).row_height(px(24.))
                .list_background(move |value, _, _| {
                    *facts.borrow_mut() = Some(value.clone());
                    div().id("inert-tree-background").size_full()
                        .on_mouse_down(MouseButton::Left, |_, _, _| panic!("Tree background intercepted input"))
                        .into_any_element()
                }))
        }
    }
    #[gpui::test]
    fn measured_layers_follow_the_same_frame_viewport_and_never_capture_row_input(cx:&mut TestAppContext) {
        let (view,cx)=cx.add_window_view(|_,cx|LayerHarness {
            state:cx.new(|cx|{let mut state=TreeState::new(cx);state.set_items((0..10000).map(|ix|TreeItem::new(format!("file-{ix}"),format!("File {ix}"))).collect(),cx).unwrap();state}),
            facts:Rc::default(),
        });
        draw(cx);
        let facts=view.read_with(cx,|view,_|view.facts.borrow().clone().unwrap());
        assert_eq!(facts.rows[0].bounds.origin.y,facts.bounds.origin.y);
        assert!(facts.rows.len()<20);
        let target=facts.rows[1].bounds.center();
        cx.simulate_mouse_move(target,None,gpui::Modifiers::default());
        cx.simulate_mouse_down(target,MouseButton::Left,gpui::Modifiers::default());
        cx.simulate_mouse_up(target,MouseButton::Left,gpui::Modifiers::default());
        draw(cx);
        let state=view.read_with(cx,|view,_|view.state.clone());
        assert_eq!(state.read_with(cx,|state,_|state.selected_index()),Some(1));
        key(cx,"end");draw(cx);
        let facts=view.read_with(cx,|view,_|view.facts.borrow().clone().unwrap());
        let selected=facts.rows.iter().find(|row|Some(&row.id)==facts.selected.as_ref()).unwrap();
        assert!(facts.bounds.contains(&selected.bounds.center()),"Selected row must be measured inside the current viewport after End: {facts:?}");
    }

}
