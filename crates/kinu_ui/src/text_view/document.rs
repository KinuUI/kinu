use std::{collections::HashMap, fmt, ops::Range, sync::Arc};
use html5ever::tendril::TendrilSink;
use markdown::mdast::Node;
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use unicase::UniCase;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextViewFormat { Markdown, Html }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextViewAlignment { Start, Center, End }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextViewLink { pub url: Arc<str>, pub title: Option<Arc<str>> }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextViewNodeKind {
    Document, Group, Paragraph, Heading(u8), BlockQuote,
    List { start: Option<u32> }, ListItem { checked: Option<bool> },
    Text(Arc<str>), Strong, Emphasis, Strikethrough, InlineCode(Arc<str>),
    Link(TextViewLink), Image { link: TextViewLink, alt: Arc<str> },
    Code { text: Arc<str>, language: Option<Arc<str>>, metadata: Option<Arc<str>> },
    Table { alignments: Arc<[TextViewAlignment]> }, TableRow, TableCell { header: bool },
    Rule, HardBreak, FootnoteDefinition(Arc<str>), FootnoteReference(Arc<str>),
}
/// Immutable node coordinates refer to the original source and rendered plain text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextViewNode {
    pub kind: TextViewNodeKind,
    pub children: Arc<[Arc<TextViewNode>]>,
    pub source_range: Option<Range<usize>>,
    pub text_range: Range<usize>,
}
impl TextViewNode {
    /// Source whitespace omitted by Markdown display parsing, retained by editing hosts.
    pub(crate) fn editable_trailing_whitespace(&self,source:&str)->Option<Range<usize>>{
        if !matches!(self.kind,TextViewNodeKind::Paragraph|TextViewNodeKind::Heading(_)){return None;}
        let range=self.source_range.as_ref()?;let end=self.children.last()?.source_range.as_ref()?.end;
        let suffix=source.get(end..range.end)?;
        (!suffix.is_empty()&&suffix.chars().all(|ch|matches!(ch,' '|'\t'))).then_some(end..range.end)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextViewParseError { pub format: TextViewFormat, pub message: Arc<str> }
impl fmt::Display for TextViewParseError {
    fn fmt(&self, f:&mut fmt::Formatter<'_>)->fmt::Result { write!(f,"Unable to parse {:?} document: {}",self.format,self.message) }
}
impl std::error::Error for TextViewParseError {}
/// Parsing is independent of GPUI, theme resolution, layout and painting.
#[derive(Clone, Debug)]
pub struct TextViewDocument {
    source: Arc<str>, text: Arc<str>, root: Arc<TextViewNode>, format: TextViewFormat,
    global_context: bool,
}
impl TextViewDocument {
    pub fn parse(source: impl Into<Arc<str>>, format: TextViewFormat)->Result<Self,TextViewParseError> {
        let source=source.into();
        let mut builder=Builder { source:source.clone(), text:String::new(), definitions:HashMap::new(), definition_source:String::new(), global_context:false, pending_space:false };
        let root=match format {
            TextViewFormat::Markdown=>{
                let ast=markdown::to_mdast(&source,&markdown::ParseOptions::gfm()).map_err(|error|TextViewParseError{format,message:error.to_string().into()})?;
                builder.collect_definitions(&ast);
                builder.markdown(&ast)?.expect("Markdown parser returns a document root")
            }
            TextViewFormat::Html=>{
                let dom=html5ever::parse_document(RcDom::default(),Default::default()).one(source.as_ref());
                builder.html(&dom.document).expect("HTML parser returns a document root")
            }
        };
        Ok(Self{source,text:builder.text.into(),root,format,global_context:builder.global_context})
    }
    pub fn source(&self)->&Arc<str>{&self.source}
    pub fn text(&self)->&Arc<str>{&self.text}
    pub fn root(&self)->&Arc<TextViewNode>{&self.root}
    pub fn format(&self)->TextViewFormat{self.format}
    pub fn blocks(&self)->&[Arc<TextViewNode>]{&self.root.children}
    /// Retains structurally and positionally unchanged nodes from a previous
    /// parse. Changed coordinates never reuse a stale renderer cache key.
    pub fn reconciled(&self,previous:&Self)->Self{
        let mut result=self.clone();result.root=reconcile_node(&self.root,&previous.root);result
    }
    /// Adds an empty presentation paragraph at EOF without inserting source text.
    /// Editing hosts can use this leaf to place a caret after atomic blocks.
    pub fn with_trailing_paragraph(&self)->Self{
        let mut document=self.clone();let mut children=document.root.children.to_vec();
        children.push(editing_paragraph(self.source.len(),self.text.len()));
        document.root=Arc::new(TextViewNode{kind:TextViewNodeKind::Document,children:children.into(),source_range:Some(0..self.source.len()),text_range:0..self.text.len()});document
    }
    /// Supplies caret slots for empty Markdown containers and an active blank paragraph.
    /// This is an editing projection; source text and read-only parsing are unchanged.
    pub(crate) fn with_editing_slots(&self,position:usize)->Result<Self,TextViewParseError>{
        let mut document=self.with_list_editing_slot(position)?;
        document.root=editing_container_slots(&document.root,&document.source);
        let has_empty_end=last_editable_slot(&document.root).is_some_and(|node|matches!(node.kind,TextViewNodeKind::Paragraph)&&node.children.is_empty()&&node.source_range.as_ref()==Some(&(self.source.len()..self.source.len())));
        if !has_empty_end{document=document.with_trailing_paragraph();}
        document.root=editing_blank_paragraphs(&document.root,&self.source,position);
        if position<=self.source.len()&&self.source.is_char_boundary(position)&&!contains_editable_position(&document.root,&self.source,position){
            let nodes=document.blocks();let left=nodes.iter().filter_map(|node|node.source_range.as_ref()).filter(|range|range.end<=position).map(|range|range.end).max().unwrap_or(0);
            let right=nodes.iter().filter_map(|node|node.source_range.as_ref()).filter(|range|range.start>=position).map(|range|range.start).min().unwrap_or(self.source.len());
            if left<right&&left<=position&&position<=right&&self.source[left..right].contains('\n')&&self.source[left..right].chars().all(char::is_whitespace){
                let mut children=nodes.to_vec();let index=children.partition_point(|node|node.source_range.as_ref().is_some_and(|range|range.start<position));
                let text=children.get(index).map_or(self.text.len(),|node|node.text_range.start);
                children.insert(index,editing_paragraph(position,text));
                let root=Arc::make_mut(&mut document.root);root.children=children.into();
            }
        }
        Ok(document)
    }
    /// Resolves an unfinished child item only in the active editing projection.
    /// The parser sees virtual content; no marker enters source or visible text.
    fn with_list_editing_slot(&self,position:usize)->Result<Self,TextViewParseError>{
        if self.format!=TextViewFormat::Markdown||position==0||position>self.source.len()||!self.source.is_char_boundary(position){return Ok(self.clone());}
        let start=self.source[..position].rfind('\n').map_or(0,|offset|offset+1);
        let end=position+self.source[position..].find('\n').unwrap_or(self.source.len()-position);
        let line=&self.source[start..end];
        if !self.source[..position].ends_with([' ','\t'])||!self.source[position..end].trim().is_empty()
            ||!line.bytes().all(|byte|byte.is_ascii_digit()||b" \t\r>+-*.)".contains(&byte)){return Ok(self.clone());}
        let Some(item)=editing_list_item(&self.root,position) else{return Ok(self.clone());};
        if item.source_range.as_ref().is_none_or(|range|range.start>=start){return Ok(self.clone());}
        let mut candidate=self.source.to_string();candidate.insert(position,'X');
        let parsed=Self::parse(Arc::<str>::from(candidate),TextViewFormat::Markdown)?;
        let Some(text_position)=editing_list_marker(&parsed.root,start,position) else{return Ok(self.clone());};
        let root=remove_editing_list_marker(&parsed.root,position,text_position).expect("A document root is not a virtual text marker");
        let mut text=parsed.text.to_string();
        assert_eq!(text.as_bytes()[text_position],b'X',"The editing marker must match its parsed text position");
        text.remove(text_position);
        Ok(Self{source:self.source.clone(),text:text.into(),root,format:self.format,global_context:parsed.global_context})
    }
    /// Reparse the open Markdown tail, retaining earlier block identities.
    /// Global references and HTML require their full parsing context.
    pub fn appended(&self,suffix:&str)->Result<Self,TextViewParseError>{
        if suffix.is_empty(){return Ok(self.clone());}
        let source:Arc<str>=format!("{}{suffix}",self.source).into();
        let Some(last)=self.blocks().last() else{return Self::parse(source,self.format);};
        let Some(range)=&last.source_range else{return Self::parse(source,self.format);};
        if self.format!=TextViewFormat::Markdown||self.global_context{return Self::parse(source,self.format);}
        let tail=Self::parse(Arc::<str>::from(&source[range.start..]),self.format)?;
        if tail.global_context{return Self::parse(source,self.format);}
        let text_offset=last.text_range.start;
        let text:Arc<str>=format!("{}{}",&self.text[..text_offset],tail.text).into();
        let mut children=self.blocks()[..self.blocks().len()-1].to_vec();
        children.extend(tail.blocks().iter().map(|node|shift_node(node,range.start,text_offset)));
        let root=Arc::new(TextViewNode{kind:TextViewNodeKind::Document,children:children.into(),source_range:Some(0..source.len()),text_range:0..text.len()});
        Ok(Self{source,text,root,format:self.format,global_context:false})
    }
}
fn editing_list_item(node:&TextViewNode,position:usize)->Option<&TextViewNode>{
    if let Some(child)=node.children.iter().find_map(|child|editing_list_item(child,position)){return Some(child);}
    (matches!(node.kind,TextViewNodeKind::ListItem{..})&&node.source_range.as_ref().is_some_and(|range|range.start<=position&&position<=range.end)).then_some(node)
}
fn editing_list_marker(node:&TextViewNode,line_start:usize,position:usize)->Option<usize>{
    if matches!(node.kind,TextViewNodeKind::ListItem{..})&&node.source_range.as_ref().is_some_and(|range|line_start<=range.start&&range.start<=position)
        &&let Some(paragraph)=node.children.first().filter(|child|child.kind==TextViewNodeKind::Paragraph)
        &&let Some(text)=paragraph.children.first()
        &&matches!(&text.kind,TextViewNodeKind::Text(value) if value.starts_with('X'))
        &&text.source_range.as_ref().is_some_and(|range|range.start==position){return Some(text.text_range.start);}
    node.children.iter().find_map(|child|editing_list_marker(child,line_start,position))
}
/// Removes the virtual byte from both semantic text and original-source offsets.
fn remove_editing_list_marker(node:&Arc<TextViewNode>,source_position:usize,text_position:usize)->Option<Arc<TextViewNode>>{
    let kind=if node.source_range.as_ref().is_some_and(|range|range.start==source_position)&&node.text_range.start==text_position
        &&let TextViewNodeKind::Text(value)=&node.kind{
        let value=value.strip_prefix('X').expect("The identified list marker begins with its virtual byte");
        if value.is_empty(){return None;}
        TextViewNodeKind::Text(value.into())
    }else{node.kind.clone()};
    let range=|range:&Range<usize>,position:usize|range.start-usize::from(range.start>position)..range.end-usize::from(range.end>position);
    Some(Arc::new(TextViewNode{kind,children:node.children.iter().filter_map(|child|remove_editing_list_marker(child,source_position,text_position)).collect(),
        source_range:node.source_range.as_ref().map(|value|range(value,source_position)),text_range:range(&node.text_range,text_position)}))
}
fn editing_container_slots(node:&Arc<TextViewNode>,source:&str)->Arc<TextViewNode>{
    let mut children=node.children.iter().map(|child|editing_container_slots(child,source)).collect::<Vec<_>>();
    let mut kind=node.kind.clone();
    // GFM requires item content after the checkbox marker. Editing an empty
    // task still needs its checkbox and caret, without adding source characters.
    if matches!(kind,TextViewNodeKind::ListItem{checked:None})&&children.first().is_some_and(|child|matches!(child.kind,TextViewNodeKind::Paragraph))
        &&let Some(range)=&children[0].source_range {
        let raw=&source[range.clone()];
        let marker=raw.trim_end_matches([' ','\t']);
        if matches!(marker,"[ ]"|"[x]"|"[X]") && (raw.len()>marker.len()||source.as_bytes().get(range.end).is_some_and(|byte|matches!(byte,b' '|b'\t'))) {
            kind=TextViewNodeKind::ListItem{checked:Some(marker!="[ ]")};children.remove(0);
        }
    }
    let empty_list_body=matches!(kind,TextViewNodeKind::ListItem{..})&&children.first().is_some_and(|child|matches!(child.kind,TextViewNodeKind::List{..}));
    if (children.is_empty()||empty_list_body)&&matches!(kind,TextViewNodeKind::ListItem{..}|TextViewNodeKind::BlockQuote)&&let Some(range)=&node.source_range{
        let mut anchor=if empty_list_body {
            let line_end=range.start+source[range.clone()].find(['\r','\n']).unwrap_or(range.len());
            let child_start=children[0].source_range.as_ref().expect("A Markdown child list has a source range").start;
            line_end.min(child_start)
        }else{range.end};
        while source.as_bytes().get(anchor).is_some_and(|byte|matches!(byte,b' '|b'\t')){anchor+=1;}
        children.insert(0,editing_paragraph(anchor,node.text_range.start));
    }
    if kind==node.kind&&children.iter().zip(node.children.iter()).all(|(a,b)|Arc::ptr_eq(a,b))&&children.len()==node.children.len(){return node.clone();}
    Arc::new(TextViewNode{kind,children:children.into(),source_range:node.source_range.clone(),text_range:node.text_range.clone()})
}
fn editing_paragraph(source:usize,text:usize)->Arc<TextViewNode>{
    Arc::new(TextViewNode{kind:TextViewNodeKind::Paragraph,children:Arc::from([]),source_range:Some(source..source),text_range:text..text})
}
/// Preserves source-encoded empty blocks without changing read-only Markdown parsing.
fn editing_blank_paragraphs(node:&Arc<TextViewNode>,source:&str,position:usize)->Arc<TextViewNode>{
    let mut children=Vec::new();
    let mut previous_end=0;
    let mut separator=0;
    for child in node.children.iter(){
        if let Some(range)=&child.source_range {
            let gap=&source[previous_end..range.start];
            if gap.chars().all(char::is_whitespace){
                let lines=gap.match_indices('\n').map(|(offset,_)|previous_end+offset+1).collect::<Vec<_>>();
                let count=lines.len().saturating_sub(separator)/2;
                for index in 0..count {
                    let line=separator+index*2;
                    let start=if line==0{previous_end}else{lines[line-1]};
                    let end=lines[line+1];
                    let anchor=if start<=position&&position<end{position}else{start};
                    children.push(editing_paragraph(anchor,child.text_range.start));
                }
            }
            previous_end=range.end;
            separator=2;
        }
        children.push(child.clone());
    }
    Arc::new(TextViewNode{kind:node.kind.clone(),children:children.into(),source_range:node.source_range.clone(),text_range:node.text_range.clone()})
}
fn last_editable_slot(node:&TextViewNode)->Option<&TextViewNode>{
    if matches!(node.kind,TextViewNodeKind::Paragraph|TextViewNodeKind::Heading(_)|TextViewNodeKind::Code{..}|TextViewNodeKind::TableCell{..}){return Some(node);}
    node.children.last().and_then(|child|last_editable_slot(child))
}
fn contains_editable_position(node:&TextViewNode,source:&str,position:usize)->bool{
    if matches!(node.kind,TextViewNodeKind::Paragraph|TextViewNodeKind::Heading(_)|TextViewNodeKind::Code{..}|TextViewNodeKind::TableCell{..})&&let Some(range)=&node.source_range{
        let mut end=range.end;while source.as_bytes().get(end).is_some_and(|byte|matches!(byte,b' '|b'\t')){end+=1;}
        if range.start<=position&&position<=end{return true;}
    }
    node.children.iter().any(|child|contains_editable_position(child,source,position))
}
fn reconcile_node(node:&Arc<TextViewNode>,previous:&Arc<TextViewNode>)->Arc<TextViewNode>{
    if node==previous{return previous.clone();}
    let children=node.children.iter().enumerate().map(|(index,child)|match previous.children.get(index){Some(previous)=>reconcile_node(child,previous),None=>child.clone()}).collect();
    Arc::new(TextViewNode{kind:node.kind.clone(),children,source_range:node.source_range.clone(),text_range:node.text_range.clone()})
}
fn shift_node(node:&TextViewNode,source:usize,text:usize)->Arc<TextViewNode>{
    Arc::new(TextViewNode{kind:node.kind.clone(),children:node.children.iter().map(|node|shift_node(node,source,text)).collect(),
        source_range:node.source_range.as_ref().map(|range|range.start+source..range.end+source),text_range:node.text_range.start+text..node.text_range.end+text})
}
fn identifier(value:&str)->UniCase<String> {
    UniCase::unicode(value.split([' ','\t','\r','\n']).filter(|part|!part.is_empty()).collect::<Vec<_>>().join(" "))
}
struct Builder { source:Arc<str>, text:String, definitions:HashMap<UniCase<String>,TextViewLink>, definition_source:String, global_context:bool, pending_space:bool }
impl Builder {
    fn collect_definitions(&mut self,node:&Node) {
        if matches!(node,Node::Definition(_)|Node::FootnoteDefinition(_)){self.global_context=true;}
        if let Node::Definition(definition)=node {
            self.definitions.entry(identifier(&definition.identifier)).or_insert_with(||TextViewLink{url:definition.url.clone().into(),title:definition.title.clone().map(Into::into)});
            if let Some(position)=node.position(){self.definition_source.push_str(&self.source[position.start.offset..position.end.offset]);self.definition_source.push('\n');}
        }
        if let Some(children)=node.children(){for child in children{self.collect_definitions(child);}}
    }
    fn finish(&mut self,kind:TextViewNodeKind,children:Vec<Arc<TextViewNode>>,source_range:Option<Range<usize>>,start:usize)->Arc<TextViewNode> {
        let end=self.text.len();
        match &kind {
            TextViewNodeKind::Paragraph|TextViewNodeKind::Heading(_)|TextViewNodeKind::Code{..}|TextViewNodeKind::BlockQuote|TextViewNodeKind::List{..}|TextViewNodeKind::Table{..}|TextViewNodeKind::Rule=>self.separator("\n\n"),
            TextViewNodeKind::ListItem{..}|TextViewNodeKind::TableRow=>self.separator("\n"),
            _=>{}
        }
        Arc::new(TextViewNode{kind,children:children.into(),source_range,text_range:start..end})
    }
    fn separator(&mut self,value:&str){self.pending_space=false;if !self.text.ends_with(value){self.text.push_str(value);}}
    fn markdown(&mut self,node:&Node)->Result<Option<Arc<TextViewNode>>,TextViewParseError> {
        let start=self.text.len();
        let source_range=node.position().map(|position|position.start.offset..position.end.offset);
        if matches!(node,Node::Paragraph(_)|Node::Heading(_)|Node::TableCell(_))&&contains_html(node) {
            return self.markdown_html_inline(node,source_range,start).map(Some);
        }
        let kind=match node {
            Node::Root(_)=>TextViewNodeKind::Document,
            Node::Paragraph(_)=>TextViewNodeKind::Paragraph,
            Node::Heading(heading)=>TextViewNodeKind::Heading(heading.depth),
            Node::Blockquote(_)=>TextViewNodeKind::BlockQuote,
            Node::List(list)=>TextViewNodeKind::List{start:if list.ordered{Some(list.start.unwrap_or(1))}else{None}},
            Node::ListItem(item)=>TextViewNodeKind::ListItem{checked:item.checked},
            Node::Strong(_)=>TextViewNodeKind::Strong,
            Node::Emphasis(_)=>TextViewNodeKind::Emphasis,
            Node::Delete(_)=>TextViewNodeKind::Strikethrough,
            Node::Text(text)=>{self.text.push_str(&text.value);TextViewNodeKind::Text(text.value.clone().into())},
            Node::InlineCode(code)=>{self.text.push_str(&code.value);TextViewNodeKind::InlineCode(code.value.clone().into())},
            Node::Code(code)=>{self.text.push_str(&code.value);TextViewNodeKind::Code{text:code.value.clone().into(),language:code.lang.clone().map(Into::into),metadata:code.meta.clone().map(Into::into)}},
            Node::Link(link)=>TextViewNodeKind::Link(TextViewLink{url:link.url.clone().into(),title:link.title.clone().map(Into::into)}),
            Node::LinkReference(link)=>TextViewNodeKind::Link(self.definitions.get(&identifier(&link.identifier)).cloned().ok_or_else(||TextViewParseError{format:TextViewFormat::Markdown,message:format!("Unresolved link definition {:?}",link.identifier).into()})?),
            Node::Image(image)=>{self.text.push_str(&image.alt);TextViewNodeKind::Image{link:TextViewLink{url:image.url.clone().into(),title:image.title.clone().map(Into::into)},alt:image.alt.clone().into()}},
            Node::ImageReference(image)=>{let link=self.definitions.get(&identifier(&image.identifier)).cloned().ok_or_else(||TextViewParseError{format:TextViewFormat::Markdown,message:format!("Unresolved image definition {:?}",image.identifier).into()})?;self.text.push_str(&image.alt);TextViewNodeKind::Image{link,alt:image.alt.clone().into()}},
            Node::Table(table)=>TextViewNodeKind::Table{alignments:table.align.iter().map(|align|match align{markdown::mdast::AlignKind::Center=>TextViewAlignment::Center,markdown::mdast::AlignKind::Right=>TextViewAlignment::End,_=>TextViewAlignment::Start}).collect()},
            Node::TableRow(_)=>TextViewNodeKind::TableRow,
            Node::TableCell(_)=>TextViewNodeKind::TableCell{header:false},
            Node::ThematicBreak(_)=>TextViewNodeKind::Rule,
            Node::Break(_)=>{self.text.push('\n');TextViewNodeKind::HardBreak},
            Node::FootnoteDefinition(footnote)=>TextViewNodeKind::FootnoteDefinition(footnote.identifier.clone().into()),
            Node::FootnoteReference(footnote)=>{self.text.push_str(&footnote.identifier);TextViewNodeKind::FootnoteReference(footnote.identifier.clone().into())},
            Node::Definition(_)=>return Ok(None),
            Node::Html(html)=>{
                let dom=html5ever::parse_document(RcDom::default(),Default::default()).one(html.value.as_str());
                return Ok(self.html(&dom.document));
            }
            _=>return Err(TextViewParseError{format:TextViewFormat::Markdown,message:format!("Unsupported enabled Markdown node: {node:?}").into()}),
        };
        let mut children=Vec::new();
        if let Some(nodes)=node.children(){for (index,child) in nodes.iter().enumerate(){
            if matches!(node,Node::TableRow(_))&&index>0{self.text.push('\t');}
            if let Some(child)=self.markdown(child)?{children.push(child);}
        }}
        if matches!(node,Node::Table(_))&&let Some(first)=children.first_mut(){
            for cell in Arc::make_mut(&mut Arc::make_mut(first).children){Arc::make_mut(cell).kind=TextViewNodeKind::TableCell{header:true};}
        }
        Ok(Some(self.finish(kind,children,source_range,start)))
    }
    fn markdown_html_inline(&mut self,node:&Node,range:Option<Range<usize>>,start:usize)->Result<Arc<TextViewNode>,TextViewParseError>{
        let range=range.expect("Markdown inline nodes have source positions");
        let mut options=markdown::Options::gfm();options.compile.allow_dangerous_html=true;
        let input=format!("{}\n\n{}",&self.source[range.clone()],self.definition_source);
        let html=markdown::to_html_with_options(&input,&options).map_err(|error|TextViewParseError{format:TextViewFormat::Markdown,message:error.to_string().into()})?;
        let dom=html5ever::parse_document(RcDom::default(),Default::default()).one(html);
        let block=find_html_inline_block(&dom.document).ok_or_else(||TextViewParseError{format:TextViewFormat::Markdown,message:format!("Inline HTML compilation produced no text block at source bytes {range:?}").into()})?;
        let mut children=Vec::new();
        for child in block.children.borrow().iter(){if let Some(child)=self.html(child){append_html_node(&mut children,child);}}
        let kind=match node{Node::Heading(heading)=>TextViewNodeKind::Heading(heading.depth),Node::TableCell(_)=>TextViewNodeKind::TableCell{header:false},_=>TextViewNodeKind::Paragraph};
        Ok(self.finish(kind,children,Some(range),start))
    }
    fn html(&mut self,node:&Handle)->Option<Arc<TextViewNode>> {
        let start=self.text.len();
        let kind=match &node.data {
            NodeData::Document=>TextViewNodeKind::Document,
            NodeData::Text{contents}=>{
                let mut value=String::new();
                for ch in contents.borrow().chars(){
                    if ch.is_ascii_whitespace(){self.pending_space=true;}else{
                        if self.pending_space && (!value.is_empty() || (!self.text.is_empty()&&!self.text.ends_with(['\n','\t',' ']))){value.push(' ');}
                        self.pending_space=false;value.push(ch);
                    }
                }
                if value.is_empty(){return None;}self.text.push_str(&value);TextViewNodeKind::Text(value.into())
            }
            NodeData::Element{name,attrs,..}=>{
                let attrs=attrs.borrow();let attr=|key:&str|attrs.iter().find(|attr|attr.name.local.as_ref()==key).map(|attr|attr.value.to_string());
                match name.local.as_ref(){
                    "head"|"script"|"style"|"template"|"title"=>return None,
                    "p"=>TextViewNodeKind::Paragraph,
                    "h1"=>TextViewNodeKind::Heading(1),"h2"=>TextViewNodeKind::Heading(2),"h3"=>TextViewNodeKind::Heading(3),"h4"=>TextViewNodeKind::Heading(4),"h5"=>TextViewNodeKind::Heading(5),"h6"=>TextViewNodeKind::Heading(6),
                    "blockquote"=>TextViewNodeKind::BlockQuote,
                    "ul"=>TextViewNodeKind::List{start:None},
                    "ol"=>TextViewNodeKind::List{start:Some(attr("start").and_then(|value|value.parse().ok()).unwrap_or(1))},
                    "li"=>TextViewNodeKind::ListItem{checked:None},
                    "strong"|"b"=>TextViewNodeKind::Strong,"em"|"i"=>TextViewNodeKind::Emphasis,"del"|"s"|"strike"=>TextViewNodeKind::Strikethrough,
                    "a"=>match attr("href"){Some(url)=>TextViewNodeKind::Link(TextViewLink{url:url.into(),title:attr("title").map(Into::into)}),None=>TextViewNodeKind::Group},
                    "img"=>{let alt=attr("alt").unwrap_or_default();self.text.push_str(&alt);TextViewNodeKind::Image{link:TextViewLink{url:attr("src").unwrap_or_default().into(),title:attr("title").map(Into::into)},alt:alt.into()}},
                    "pre"=>{
                        let value=html_text(node);let code=node.children.borrow().iter().find(|child|matches!(&child.data,NodeData::Element{name,..} if name.local.as_ref()=="code")).cloned();
                        let language=code.and_then(|code|match &code.data{NodeData::Element{attrs,..}=>attrs.borrow().iter().find(|attr|attr.name.local.as_ref()=="class").and_then(|attr|attr.value.split_ascii_whitespace().find_map(|class|class.strip_prefix("language-").map(Arc::from))),_=>None});
                        self.text.push_str(&value);return Some(self.finish(TextViewNodeKind::Code{text:value.into(),language,metadata:None},Vec::new(),None,start));
                    }
                    "code"=>{let value=html_text(node);self.text.push_str(&value);return Some(self.finish(TextViewNodeKind::InlineCode(value.into()),Vec::new(),None,start));}
                    "table"=>TextViewNodeKind::Table{alignments:Arc::from([])},"tr"=>TextViewNodeKind::TableRow,"td"=>TextViewNodeKind::TableCell{header:false},"th"=>TextViewNodeKind::TableCell{header:true},
                    "hr"=>TextViewNodeKind::Rule,"br"=>{self.text.push('\n');TextViewNodeKind::HardBreak},
                    _=>TextViewNodeKind::Group,
                }
            }
            _=>return None,
        };
        let mut children=Vec::new();let mut cells=0;
        for child in node.children.borrow().iter(){
            if matches!(kind,TextViewNodeKind::TableRow)&&matches!(&child.data,NodeData::Element{name,..} if matches!(name.local.as_ref(),"td"|"th")){
                if cells>0{self.text.push('\t');}cells+=1;
            }
            if matches!(&child.data,NodeData::Element{name,..} if matches!(name.local.as_ref(),"code"|"img")) && self.pending_space {
                self.pending_space=false;
                if !self.text.is_empty()&&!self.text.ends_with(['\n','\t',' ']){
                    let start=self.text.len();self.text.push(' ');
                    children.push(self.finish(TextViewNodeKind::Text(Arc::from(" ")),Vec::new(),None,start));
                }
            }
            if let Some(child)=self.html(child){append_html_node(&mut children,child);}
        }
        Some(self.finish(kind,children,None,start))
    }
}
fn append_html_node(children:&mut Vec<Arc<TextViewNode>>,node:Arc<TextViewNode>){
    if matches!(node.kind,TextViewNodeKind::Group|TextViewNodeKind::Document){children.extend(node.children.iter().cloned());}else{children.push(node);}
}
fn contains_html(node:&Node)->bool{matches!(node,Node::Html(_))||node.children().is_some_and(|children|children.iter().any(contains_html))}
fn find_html_inline_block(node:&Handle)->Option<Handle>{
    if matches!(&node.data,NodeData::Element{name,..} if matches!(name.local.as_ref(),"p"|"h1"|"h2"|"h3"|"h4"|"h5"|"h6")){return Some(node.clone());}
    node.children.borrow().iter().find_map(find_html_inline_block)
}
fn html_text(node:&Handle)->String {
    match &node.data {NodeData::Text{contents}=>contents.borrow().to_string(),_=>node.children.borrow().iter().map(html_text).collect()}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn walk(node:&TextViewNode,visit:&mut impl FnMut(&TextViewNode)){visit(node);for child in node.children.iter(){walk(child,visit);}}
    #[test]
    fn html_inline_atoms_keep_surrounding_whitespace_in_source_order(){
        let doc=TextViewDocument::parse("<p>Inline <code>code</code>, <em>emphasis</em>, and text.</p>",TextViewFormat::Html).unwrap();
        assert_eq!(doc.text().trim_end(),"Inline code, emphasis, and text.");
        let mut spans=Vec::new();walk(doc.root(),&mut |node|{if let TextViewNodeKind::InlineCode(text)=&node.kind{spans.push((text.clone(),node.text_range.clone()));}});
        assert_eq!(spans[0].0.as_ref(),"code");assert_eq!(&doc.text()[spans[0].1.clone()],"code");
    }
    #[test]
    fn markdown_keeps_structure_plain_text_and_utf8_source_coordinates(){
        let source="# Hello 日本\n\nA **strong** [link][ID].\n\n- [x] Done\n- [ ] Next\n\n| One | Two |\n| :-- | --: |\n| a | b |\n\n```rust\nlet x = 1;\n```\n\n[ id ]: https://example.com\n";
        let doc=TextViewDocument::parse(source,TextViewFormat::Markdown).unwrap();
        assert!(doc.text().contains("Hello 日本"));assert!(!doc.text().contains("**"));
        let mut kinds=Vec::new();walk(doc.root(),&mut|node|{kinds.push(node.kind.clone());assert!(doc.text().get(node.text_range.clone()).is_some());if let Some(range)=&node.source_range{assert!(source.get(range.clone()).is_some());}});
        assert!(kinds.iter().any(|kind|matches!(kind,TextViewNodeKind::ListItem{checked:Some(true)})));
        assert!(kinds.iter().any(|kind|matches!(kind,TextViewNodeKind::Code{language:Some(language),..} if language.as_ref()=="rust")));
        assert!(kinds.iter().any(|kind|matches!(kind,TextViewNodeKind::Table{alignments} if alignments.as_ref()==[TextViewAlignment::Start,TextViewAlignment::End])));
        assert!(kinds.iter().any(|kind|matches!(kind,TextViewNodeKind::Link(link) if link.url.as_ref()=="https://example.com")));
    }
    #[test]
    fn simple_html_uses_the_same_model_and_preserves_code_whitespace(){
        let doc=TextViewDocument::parse("<h2>Title</h2><p>Hello <strong>日本</strong> <a href='/a'>link</a>.</p><pre><code class='language-rust'>let a = 1;\n  a</code></pre><script>bad()</script>",TextViewFormat::Html).unwrap();
        assert!(doc.text().contains("Hello 日本 link."));assert!(!doc.text().contains("bad()"));
        let mut code=None;walk(doc.root(),&mut|node|if let TextViewNodeKind::Code{text,language,..}=&node.kind{code=Some((text.clone(),language.clone()));});
        assert_eq!(code,Some((Arc::from("let a = 1;\n  a"),Some(Arc::from("rust")))));
    }
    #[test]
    fn html_wrappers_are_transparent_and_empty_table_cells_keep_columns(){
        let html=TextViewDocument::parse("<h2>Title</h2><table><tr><th>A</th><th></th><th>C</th></tr><tr><td></td><td>B</td><td></td></tr></table>",TextViewFormat::Html).unwrap();
        assert!(matches!(html.blocks()[0].kind,TextViewNodeKind::Heading(2)));
        assert!(html.text().contains("A\t\tC\n\tB\t\n"));
        let markdown=TextViewDocument::parse("| A | | C |\n| - | - | - |\n| | B | |",TextViewFormat::Markdown).unwrap();
        assert!(markdown.text().contains("A\t\tC\n\tB\t\n"));
        assert!(matches!(markdown.blocks()[0].children[0].children[0].kind,TextViewNodeKind::TableCell{header:true}));
    }
    #[test]
    fn paired_inline_html_preserves_marks_and_markdown_reference_context(){
        let doc=TextViewDocument::parse("Hello <strong>日本 and *emphasis*</strong> [link][ref].\n\n[ref]: https://example.com",TextViewFormat::Markdown).unwrap();
        assert_eq!(doc.blocks().len(),1);
        assert!(doc.text().contains("Hello 日本 and emphasis link."));
        let mut strong=false;let mut emphasis=false;let mut link=false;
        walk(doc.root(),&mut|node|match &node.kind{TextViewNodeKind::Strong=>strong=true,TextViewNodeKind::Emphasis=>emphasis=true,TextViewNodeKind::Link(value)=>link=value.url.as_ref()=="https://example.com",_=>{}});
        assert!(strong&&emphasis&&link);
    }
    #[test]
    fn streaming_reparses_only_the_open_tail_and_preserves_stable_blocks(){
        let first=TextViewDocument::parse("# Stable\n\nhello *wor",TextViewFormat::Markdown).unwrap();
        let next=first.appended("ld*\n\nnext").unwrap();
        let full=TextViewDocument::parse(next.source().clone(),TextViewFormat::Markdown).unwrap();
        assert!(Arc::ptr_eq(&first.blocks()[0],&next.blocks()[0]));
        assert_eq!(next.text(),full.text());assert_eq!(next.root(),full.root());
        let referenced=TextViewDocument::parse("[link][id]\n\nlast",TextViewFormat::Markdown).unwrap().appended("\n\n[id]: https://example.com").unwrap();
        let mut found=false;walk(referenced.root(),&mut|node|if matches!(node.kind,TextViewNodeKind::Link(_)){found=true;});assert!(found);
    }
    #[test]
    fn editing_blank_paragraphs_preserve_heading_spacing_and_read_only_source(){
        for (source,empty) in [("\n\n# Heading",2),("Before\n\n# Heading",1),("Before\n\n\n\n# Heading",2),("\r\n\r\n# 日本🙂",2),("\n\n\n\n# Heading",3)] {
            let plain=TextViewDocument::parse(source,TextViewFormat::Markdown).unwrap();
            let original=plain.root().clone();
            let edited=plain.with_editing_slots(source.len()).unwrap();
            let count=edited.blocks().iter().filter(|node|node.kind==TextViewNodeKind::Paragraph&&node.children.is_empty()).count();
            assert_eq!(count,empty,"{source:?}");
            assert_eq!(edited.source().as_ref(),source);
            assert_eq!(edited.text(),plain.text());
            assert_eq!(plain.root(),&original);
            for node in edited.blocks(){assert!(source.get(node.source_range.clone().unwrap()).is_some());}
        }
    }
    #[test]
    fn active_empty_child_lists_preserve_source_and_original_byte_ranges(){
        for source in ["- Parent\n  - ","1. Parent\n   1. ","* Parent\n  * ","+ Parent\n  + ","- 日本🙂\n  - ","- Parent\r\n  - ","> - Parent\n>   - ","- Parent\n  - \n\nAfter"] {
            let position=source.find(" \n\nAfter").map_or(source.len(),|at|at+1);
            let plain=TextViewDocument::parse(source,TextViewFormat::Markdown).unwrap();
            let edited=plain.with_editing_slots(position).unwrap();
            assert_eq!(edited.source().as_ref(),source);
            let mut items=0;let mut empty=0;
            walk(edited.root(),&mut|node|{
                if matches!(node.kind,TextViewNodeKind::ListItem{..}){items+=1;}
                if node.kind==TextViewNodeKind::Paragraph&&node.children.is_empty()&&node.source_range.as_ref()==Some(&(position..position)){empty+=1;}
                assert!(edited.text().get(node.text_range.clone()).is_some(),"{source:?}: {node:?}");
                if let Some(range)=&node.source_range{assert!(source.get(range.clone()).is_some(),"{source:?}: {node:?}");}
                assert!(!matches!(&node.kind,TextViewNodeKind::Text(value) if value.as_ref()=="X"));
            });
            assert_eq!(items,2,"{source:?}");assert_eq!(empty,1,"{source:?}");
            assert!(!edited.text().contains('X'));
            if source.ends_with("After"){assert!(edited.text().contains("After"));}
        }
    }
    #[test]
    fn editing_slots_preserve_authored_setext_and_read_only_parsing(){
        for source in ["Heading\n- ","- Heading\n  -","- Heading\n  --- ","- Heading\n  === "] {
            let plain=TextViewDocument::parse(source,TextViewFormat::Markdown).unwrap();
            let mut before=Vec::new();walk(plain.root(),&mut|node|if matches!(node.kind,TextViewNodeKind::Heading(_)){before.push(node.kind.clone());});
            let edited=plain.with_editing_slots(source.len()).unwrap();
            let mut after=Vec::new();walk(edited.root(),&mut|node|if matches!(node.kind,TextViewNodeKind::Heading(_)){after.push(node.kind.clone());});
            assert_eq!(after,before,"{source:?}");assert!(!before.is_empty(),"{source:?}");
            assert_eq!(plain.source(),edited.source());
        }
        let source="- Parent\n  - ";
        let plain=TextViewDocument::parse(source,TextViewFormat::Markdown).unwrap();
        let original=plain.root().clone();
        let _=plain.with_editing_slots(source.len()).unwrap();
        assert_eq!(plain.root(),&original);
    }

}
