//! Mixed-style inline measurement built on the existing platform text shaper.
use crate::{App, Bounds, Corners, Edges, Hsla, LineLayout, Pixels, Point, Refineable, ShapedLine,
    SharedString, Size, TextAlign, TextStyle, TextStyleRefinement, Window, fill, point, px, size};
use std::{ops::{Deref, Range}, sync::Arc};

/// A text span whose geometry is independent of adjacent spans' font sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct RichTextSpan {
    /// Source text; inline elements occupy one object-replacement character.
    pub text: SharedString,
    /// Overrides applied to the inherited paragraph style.
    pub style: TextStyleRefinement,
    /// Inline-box padding. Vertical padding does not increase line leading.
    pub padding: Edges<Pixels>,
    /// Rounded background behind this span.
    pub background: Option<Hsla>,
    /// Corner radius for the span background.
    pub radius: Pixels,
    /// Reserved geometry for an embedded element.
    pub inline_box: Option<RichTextInlineBox>,
}
/// Atomic inline content shares text wrapping and source-byte coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct RichTextInlineBox {
    /// Layout space occupied by the element.
    pub size: Size<Pixels>,
    /// Distance from the top of the element to its text baseline.
    pub baseline: Pixels,
    /// Optional width constraint, resolved against the paragraph width.
    pub max_width: Option<crate::DefiniteLength>,
}
impl RichTextSpan {
    /// Creates text inheriting the surrounding paragraph style.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), style: Default::default(), padding: Default::default(), background: None, radius: px(0.), inline_box: None }
    }
    /// Reserves one atomic inline element with an explicit baseline.
    pub fn inline(size:Size<Pixels>,baseline:Pixels)->Self {
        assert!(size.width>=px(0.)&&size.height>=px(0.)&&baseline>=px(0.)&&baseline<=size.height,"Inline box requires nonnegative size and a baseline inside its height");
        let mut span=Self::new("\u{fffc}");
        span.inline_box=Some(RichTextInlineBox{size,baseline,max_width:None});span
    }
}
#[derive(Clone)]
struct Piece {
    range: Range<usize>, span: usize, style: TextStyle, font_size: Pixels, line_height: Pixels,
    left: Pixels, right: Pixels, top: Pixels, bottom: Pixels,
    starts_span: bool, ends_span: bool,
}
struct ShapedPiece { piece: Piece, shaped: ShapedLine }
impl Deref for ShapedPiece {
    type Target=Piece;
    fn deref(&self)->&Piece{&self.piece}
}
#[derive(Clone)]
struct Fragment {
    range: Range<usize>, span: usize, shaped: ShapedLine, line_height: Pixels,
    text_origin: Point<Pixels>, bounds: Bounds<Pixels>,
    corners: Corners<Pixels>,
}
/// The visual side of a caret shared by two lines at a soft wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RichTextAffinity {
    /// The end of the preceding visual line.
    Upstream,
    /// The beginning of the following visual line.
    Downstream,
}
/// A rendered UTF-8 byte position including its soft-wrap side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RichTextCaret {
    /// UTF-8 byte offset in the shaped text.
    pub index: usize,
    /// Preferred line when the byte offset is shared by a soft wrap.
    pub affinity: RichTextAffinity,
}
/// A measured line exposes its common baseline and source-byte range.
#[derive(Clone, Debug)]
pub struct RichTextLine {
    /// Source-byte range covered by this line.
    pub range: Range<usize>,
    /// Line box in local coordinates.
    pub bounds: Bounds<Pixels>,
    /// Baseline measured from the paragraph's top edge.
    pub baseline: Pixels,
    fragments: Range<usize>,
}
/// Geometry used for painting and pointer-to-source conversion is identical.
pub struct RichTextLayout {
    text: SharedString, spans: Vec<RichTextSpan>, fragments: Vec<Fragment>,
    lines: Vec<RichTextLine>, size: Size<Pixels>,
}
impl RichTextLayout {
    /// Concatenated text in the coordinate system used by hit testing.
    pub fn text(&self) -> &SharedString { &self.text }
    /// Natural bounds of all wrapped lines.
    pub fn size(&self) -> Size<Pixels> { self.size }
    /// Wrapped line boxes and baselines.
    pub fn lines(&self) -> &[RichTextLine] { &self.lines }
    /// Measures spans using the current inherited style and a nonnegative wrap width.
    pub fn shape(spans: &[RichTextSpan], width: Pixels, window: &Window) -> Self {
        Self::shape_with_style(spans, width, &window.text_style(), window.rem_size(), window)
    }
    fn shape_with_style(spans: &[RichTextSpan], width: Pixels, inherited: &TextStyle, rem_size: Pixels, window: &Window) -> Self {
        assert!(width >= px(0.) && f32::from(width).is_finite(), "Rich text wrap width must be finite and nonnegative");
        let base_size=inherited.font_size.to_pixels(rem_size);
        let base_height=inherited.line_height.to_pixels(base_size.into(),rem_size);
        let base=window.text_system().shape_line("".into(),base_size,&[inherited.to_run(0)],None);
        let base_leading=(base_height-base.ascent-base.descent)/2.;
        let strut=(base_leading+base.ascent,base_leading+base.descent);
        let mut result = Self { text: spans.iter().map(|span|span.text.as_ref()).collect::<String>().into(), spans: spans.to_vec(), fragments:Vec::new(), lines:Vec::new(), size:Size::default() };
        let mut pieces=Vec::new(); let mut offset=0; let mut paragraph_start=0;
        for (index,span) in spans.iter().enumerate() {
            let mut style=inherited.clone(); style.refine(&span.style);
            let font_size=style.font_size.to_pixels(rem_size);
            let line_height=style.line_height.to_pixels(font_size.into(),rem_size);
            let parts=span.text.split_inclusive('\n').collect::<Vec<_>>();
            for (part_index,part) in parts.iter().enumerate() {
                let text=part.strip_suffix('\n').unwrap_or(part);
                pieces.push(Piece{range:offset..offset+text.len(),span:index,style:style.clone(),font_size,line_height,
                    left:if part_index==0{span.padding.left}else{px(0.)},right:if part_index+1==parts.len(){span.padding.right}else{px(0.)},top:span.padding.top,bottom:span.padding.bottom,
                    starts_span:part_index==0,ends_span:part_index+1==parts.len()});
                offset+=text.len();
                if part.ends_with('\n') {
                    result.paragraph(&pieces,paragraph_start..offset,width,strut,inherited.text_align,window);
                    pieces.clear();offset+=1;paragraph_start=offset;
                }
            }
        }
        if !pieces.is_empty() || result.lines.is_empty() || result.text.ends_with('\n') {
            result.paragraph(&pieces,paragraph_start..offset,width,strut,inherited.text_align,window);
        }
        result
    }
    fn plain_piece(&self,piece:&Piece)->bool {
        let span=&self.spans[piece.span];
        span.inline_box.is_none()&&span.background.is_none()&&span.padding==Edges::default()
    }
    fn shape_pieces(&self,pending:&[Piece],width:Pixels,window:&Window)->Vec<ShapedPiece> {
        let mut result=Vec::new();let mut start=0;
        while start<pending.len() {
            let first=&pending[start];let mut end=start+1;
            if self.plain_piece(first) {
                while end<pending.len()&&self.plain_piece(&pending[end])&&pending[end].font_size==first.font_size&&pending[end].line_height==first.line_height {end+=1;}
            }
            let mut piece=first.clone();piece.range.end=pending[end-1].range.end;
            let runs=pending[start..end].iter().map(|piece|piece.style.to_run(piece.range.len())).collect::<Vec<_>>();
            let mut shaped=window.text_system().shape_line(self.text[piece.range.clone()].to_owned().into(),piece.font_size,&runs,None);
            if let Some(inline)=&self.spans[piece.span].inline_box {
                assert_eq!(self.spans[piece.span].text.as_ref(),"\u{fffc}","An inline box must occupy one object-replacement character");
                let limit=inline.max_width.map(|limit|limit.to_pixels(width.into(),window.rem_size()));
                let scale=if inline.size.width>px(0.){limit.map_or(1.,|limit|f32::from(limit)/f32::from(inline.size.width)).clamp(0.,1.)}else{1.};
                let size=inline.size.map(|length|length*scale);let baseline=inline.baseline*scale;
                shaped.layout=Arc::new(LineLayout{font_size:shaped.font_size,width:size.width,ascent:baseline,descent:size.height-baseline,runs:shaped.runs.clone(),len:shaped.len});
                piece.line_height=size.height;
            }
            result.push(ShapedPiece{piece,shaped});start=end;
        }
        result
    }
    fn paragraph(&mut self,pieces:&[Piece],range:Range<usize>,width:Pixels,strut:(Pixels,Pixels),align:TextAlign,window:&Window) {
        let pieces=self.shape_pieces(pieces,width,window);
        let mut composed=LineLayout{len:range.len(),..Default::default()};
        let mut x=px(0.);
        for piece in &pieces {
            x+=piece.left;
            for run in &piece.shaped.runs {
                let mut run=run.clone();
                for glyph in &mut run.glyphs {glyph.position.x+=x;glyph.index+=piece.range.start-range.start;}
                composed.runs.push(run);
            }
            x+=piece.shaped.width()+piece.right;
        }
        composed.width=x;
        let text=&self.text[range.clone()];
        for part in composed.wrap_byte_ranges(text,width) {
            let line_range=range.start+part.start..range.start+part.end;
            let first=self.fragments.len();let mut x=px(0.);let mut ascent=strut.0;let mut descent=strut.1;
            let first_piece=pieces.partition_point(|piece|piece.range.end<=line_range.start);
            let end_piece=pieces.partition_point(|piece|piece.range.start<line_range.end);
            for piece in &pieces[first_piece..end_piece.max(first_piece)] {
                let start=piece.range.start.max(line_range.start);let end=piece.range.end.min(line_range.end);
                if start>=end {continue;}
                let local=start-piece.range.start..end-piece.range.start;
                let shaped=if self.spans[piece.span].inline_box.is_some(){piece.shaped.clone()}else{
                    let (_,tail)=piece.shaped.split_at(local.start);tail.split_at(local.len()).0
                };
                let left=if start==piece.range.start{piece.left}else{px(0.)};let right=if end==piece.range.end{piece.right}else{px(0.)};
                let leading=(piece.line_height-shaped.ascent-shaped.descent)/2.;
                // Inline padding decorates the box without increasing line leading.
                let above=leading+shaped.ascent;let below=leading+shaped.descent;
                ascent=ascent.max(above);descent=descent.max(below);
                let box_width=left+shaped.width()+right;
                let box_height=shaped.ascent+shaped.descent+piece.top+piece.bottom;
                let box_top=-shaped.ascent-piece.top;
                let radius=self.spans[piece.span].radius;
                let left_radius=if start==piece.range.start&&piece.starts_span{radius}else{px(0.)};
                let right_radius=if end==piece.range.end&&piece.ends_span{radius}else{px(0.)};
                self.fragments.push(Fragment{range:start..end,span:piece.span,shaped,line_height:piece.line_height,
                    text_origin:point(x+left,-above),bounds:Bounds::new(point(x,box_top),size(box_width,box_height)),
                    corners:Corners{top_left:left_radius,bottom_left:left_radius,top_right:right_radius,bottom_right:right_radius}});
                x+=box_width;
            }
            let baseline=self.size.height+ascent;
            let alignment=if width<px(f32::MAX){match align{TextAlign::Left=>px(0.),TextAlign::Center=>(width-x).max(px(0.))/2.,TextAlign::Right=>(width-x).max(px(0.))}}else{px(0.)};
            for fragment in &mut self.fragments[first..] {fragment.text_origin+=point(alignment,baseline);fragment.bounds.origin+=point(alignment,baseline);}
            let bounds=Bounds::new(point(alignment,self.size.height),size(x,ascent+descent));
            self.size.height+=bounds.size.height;self.size.width=self.size.width.max(if align!=TextAlign::Left&&width<px(f32::MAX){width}else{x});
            self.lines.push(RichTextLine{range:line_range,bounds,baseline,fragments:first..self.fragments.len()});
        }
    }
    /// Finds the nearest source byte to an untransformed, element-local position.
    pub fn index_for_position(&self,position:Point<Pixels>)->usize {
        if self.lines.is_empty(){return 0;}
        let line=&self.lines[self.lines.partition_point(|line|line.bounds.bottom()<=position.y).min(self.lines.len()-1)];
        let fragments=&self.fragments[line.fragments.clone()];
        let Some(fragment)=fragments.iter().find(|fragment|position.x<fragment.bounds.right()).or(fragments.last()) else{return line.range.start;};
        fragment.range.start+fragment.shaped.closest_index_for_x(position.x-fragment.text_origin.x)
    }
    /// Returns the local origin of the character's line-height box.
    pub fn position_for_index(&self,index:usize)->Option<Point<Pixels>> {
        if index>self.text.len() || !self.text.is_char_boundary(index){return None;}
        let line=self.lines.iter().rev().find(|line|line.range.start<=index&&index<=line.range.end)?;
        self.fragments[line.fragments.clone()].iter().find(|fragment|fragment.range.start<=index&&index<=fragment.range.end)
            .map(|fragment|fragment.text_origin+point(fragment.shaped.x_for_index(index-fragment.range.start),px(0.)))
            .or(Some(line.bounds.origin))
    }
    /// Hit-tests the actual line and keeps its side at a shared wrap boundary.
    pub fn caret_for_position(&self, position: Point<Pixels>) -> RichTextCaret {
        let index = self.index_for_position(position);
        let line = self.lines.get(self.lines.partition_point(|line| line.bounds.bottom() <= position.y).min(self.lines.len().saturating_sub(1)));
        let affinity = if line.is_some_and(|line| line.range.start < index && line.range.end == index) { RichTextAffinity::Upstream } else { RichTextAffinity::Downstream };
        RichTextCaret { index, affinity }
    }
    /// A caret box from the same fragments used to paint, with no re-shaping.
    pub fn bounds_for_caret(&self, caret: RichTextCaret, width: Pixels) -> Option<Bounds<Pixels>> {
        if caret.index > self.text.len() || !self.text.is_char_boundary(caret.index) || width <= px(0.) { return None; }
        let eligible = |line: &&RichTextLine| line.range.start <= caret.index && caret.index <= line.range.end;
        let line = match caret.affinity {
            RichTextAffinity::Upstream => self.lines.iter().find(eligible),
            RichTextAffinity::Downstream => self.lines.iter().rev().find(eligible),
        }?;
        let fragments = &self.fragments[line.fragments.clone()];
        let fragment = match caret.affinity {
            RichTextAffinity::Upstream => fragments.iter().rev().find(|fragment| fragment.range.start < caret.index && caret.index <= fragment.range.end).or_else(|| fragments.first()),
            RichTextAffinity::Downstream => fragments.iter().find(|fragment| fragment.range.start <= caret.index && caret.index < fragment.range.end).or_else(|| fragments.last()),
        };
        let x = fragment.map_or(line.bounds.left(), |fragment| fragment.text_origin.x + fragment.shaped.x_for_index(caret.index.saturating_sub(fragment.range.start)));
        Some(Bounds::new(point(x, line.bounds.top()), size(width, line.bounds.size.height)))
    }
    /// Returns line boxes covering a source-byte selection in local coordinates.
    pub fn bounds_for_range(&self,range:Range<usize>)->Vec<Bounds<Pixels>> {
        assert!(range.start<=range.end&&range.end<=self.text.len()&&self.text.is_char_boundary(range.start)&&self.text.is_char_boundary(range.end),"RichText selection must be an ordered UTF-8 byte range inside the source");
        self.lines.iter().filter_map(|line|{
            let start=range.start.max(line.range.start);let end=range.end.min(line.range.end);
            if start>=end{return None;}
            let x_for=|index:usize|self.fragments[line.fragments.clone()].iter().find(|fragment|fragment.range.start<=index&&index<=fragment.range.end)
                .map(|fragment|fragment.text_origin.x+fragment.shaped.x_for_index(index-fragment.range.start));
            let left=x_for(start)?;let right=x_for(end)?;
            Some(Bounds::new(point(left,line.bounds.top()),size((right-left).max(px(0.)),line.bounds.size.height)))
        }).collect()
    }
    /// Paints measured fragments at the supplied element origin.
    pub fn paint(&self,origin:Point<Pixels>,window:&mut Window,cx:&mut App)->anyhow::Result<()> {
        for fragment in &self.fragments {
            let span=&self.spans[fragment.span];
            if span.inline_box.is_some(){continue;}
            if let Some(background)=span.background {
                let mut quad=fill(Bounds::new(origin+fragment.bounds.origin,fragment.bounds.size),background);
                quad.corner_radii=fragment.corners;window.paint_quad(quad);
            }
            fragment.shaped.paint_background(origin+fragment.text_origin,fragment.line_height,TextAlign::Left,None,window,cx)?;
            fragment.shaped.paint(origin+fragment.text_origin,fragment.line_height,TextAlign::Left,None,window,cx)?;
        }
        Ok(())
    }
}
/// Owners retain this cache; unchanged content, fonts and width reuse the layout.
#[derive(Default)]
pub struct RichTextLayoutCache {
    key:Option<(Vec<RichTextSpan>,TextStyle,Pixels,Pixels)>, layout:Option<Arc<RichTextLayout>>, measurements:usize,
}
impl RichTextLayoutCache {
    /// Reuses the measured layout when content, inherited style and width agree.
    pub fn measure(&mut self,spans:&[RichTextSpan],width:Pixels,window:&Window)->Arc<RichTextLayout> {
        self.measure_with_style(spans,width,&window.text_style(),window.rem_size(),window)
    }
    fn measure_with_style(&mut self,spans:&[RichTextSpan],width:Pixels,style:&TextStyle,rem_size:Pixels,window:&Window)->Arc<RichTextLayout> {
        let key=(spans.to_vec(),style.clone(),width,rem_size);
        if self.key.as_ref()==Some(&key){return self.layout.as_ref().expect("Cached rich text layout").clone();}
        let layout=Arc::new(RichTextLayout::shape_with_style(spans,width,style,rem_size,window));
        self.key=Some(key);self.layout=Some(layout.clone());self.measurements+=1;layout
    }
    /// Number of layout computations performed by this cache.
    pub fn measurements(&self)->usize{self.measurements}
}

/// Retained measurement and source geometry for a rich-text element.
#[derive(Clone, Default)]
pub struct RichTextState(std::rc::Rc<std::cell::RefCell<RichTextStateInner>>);
#[derive(Default)]
struct RichTextStateInner {
    cache: RichTextLayoutCache,
    layout: Option<Arc<RichTextLayout>>,
    bounds: Option<Bounds<Pixels>>,
}
impl RichTextState {
    /// Most recently measured layout.
    pub fn layout(&self)->Option<Arc<RichTextLayout>> { self.0.borrow().layout.clone() }
    /// Element-layout bounds before visual transforms.
    pub fn bounds(&self)->Option<Bounds<Pixels>> { self.0.borrow().bounds }
}

/// Inline text with per-span font geometry and one shared line baseline.
pub struct RichText {
    id: crate::ElementId,
    spans: Vec<RichTextSpan>,
    state: RichTextState,
    children: Vec<(usize,crate::AnyElement)>,
}
impl RichText {
    /// Creates a paragraph from styled text and atomic inline spans.
    pub fn new(id:impl Into<crate::ElementId>,spans:impl IntoIterator<Item=RichTextSpan>)->Self {
        Self{id:id.into(),spans:spans.into_iter().collect(),state:RichTextState::default(),children:Vec::new()}
    }
    /// Retains measurement and source geometry across frames.
    pub fn with_state(mut self,state:&RichTextState)->Self { self.state=state.clone(); self }
    /// Supplies the element occupying an atomic inline span.
    pub fn inline_element(mut self,span:usize,element:impl crate::IntoElement)->Self {
        assert!(self.spans.get(span).is_some_and(|span|span.inline_box.is_some()),"Inline element must refer to an inline-box span");
        assert!(!self.children.iter().any(|(index,_)|*index==span),"Inline span already has an element");
        self.children.push((span,element.into_any_element()));self
    }
}
impl crate::IntoElement for RichText {
    type Element=Self;
    fn into_element(self)->Self {self}
}
impl crate::Element for RichText {
    type RequestLayoutState=(TextStyle,Pixels);
    type PrepaintState=();
    fn id(&self)->Option<crate::ElementId>{Some(self.id.clone())}
    fn source_location(&self)->Option<&'static core::panic::Location<'static>>{None}
    fn a11y_role(&self)->Option<crate::accesskit::Role>{Some(if self.children.is_empty(){crate::accesskit::Role::Label}else{crate::accesskit::Role::GenericContainer})}
    fn write_a11y_info(&self,node:&mut crate::accesskit::Node){
        node.set_value(self.spans.iter().map(|span|span.text.as_ref()).collect::<String>());
    }
    fn request_layout(&mut self,_:Option<&crate::GlobalElementId>,_:Option<&crate::InspectorElementId>,window:&mut Window,_:&mut App)->(crate::LayoutId,Self::RequestLayoutState){
        assert_eq!(self.spans.iter().filter(|span|span.inline_box.is_some()).count(),self.children.len(),"Every inline-box span requires one element");
        let style=window.text_style();let rem_size=window.rem_size();
        let spans=self.spans.clone();let state=self.state.clone();let measured_style=style.clone();
        let id=window.request_measured_layout(Default::default(),move|known,available,window,_|{
            let width=known.width.or(match available.width {crate::AvailableSpace::Definite(width)=>Some(width),_=>None}).unwrap_or(px(f32::MAX)).max(px(0.));
            let mut retained=state.0.borrow_mut();
            let layout=retained.cache.measure_with_style(&spans,width,&measured_style,rem_size,window);
            let size=layout.size();retained.layout=Some(layout);size
        });
        (id,(style,rem_size))
    }
    fn prepaint(&mut self,_:Option<&crate::GlobalElementId>,_:Option<&crate::InspectorElementId>,bounds:Bounds<Pixels>,style:&mut Self::RequestLayoutState,window:&mut Window,cx:&mut App){
        let mut retained=self.state.0.borrow_mut();
        let layout=retained.cache.measure_with_style(&self.spans,bounds.size.width.max(px(0.)),&style.0,style.1,window);
        retained.layout=Some(layout.clone());retained.bounds=Some(bounds);drop(retained);
        for (index,child) in &mut self.children {
            let fragment=layout.fragments.iter().find(|fragment|fragment.span==*index).expect("Inline box requires measured geometry");
            let available=fragment.bounds.size.map(crate::AvailableSpace::Definite);
            child.prepaint_as_root(bounds.origin+fragment.bounds.origin,available,window,cx);
        }
    }
    fn paint(&mut self,_:Option<&crate::GlobalElementId>,_:Option<&crate::InspectorElementId>,bounds:Bounds<Pixels>,_:&mut Self::RequestLayoutState,_:&mut (),window:&mut Window,cx:&mut App){
        self.state.layout().expect("RichText requires measured layout before paint").paint(bounds.origin,window,cx).expect("RichText shaped fragments must paint");
        for (_,child) in &mut self.children{child.paint(window,cx);}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, IntoElement, ParentElement, Render, TestAppContext, Styled, div};
    struct Host;
    impl Render for Host {
        fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement {div()}
    }
    fn spans()->Vec<RichTextSpan>{
        let mut body=RichTextSpan::new("Body 日本 ");body.style.font_size=Some(px(13.).into());body.style.line_height=Some(px(20.).into());
        let mut code=RichTextSpan::new("code");code.style.font_size=Some(px(12.).into());code.style.line_height=Some(px(16.).into());code.padding=Edges{top:px(2.),right:px(3.),bottom:px(2.),left:px(3.)};code.radius=px(4.);code.background=Some(crate::black());
        let mut tail=RichTextSpan::new(" follows here");tail.style.font_size=Some(px(13.).into());tail.style.line_height=Some(px(20.).into());
        vec![body,code,tail]
    }
    #[crate::test]
    fn mixed_sizes_share_one_baseline_and_preserve_padding(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
            let mut style=window.text_style();style.font_size=px(13.).into();style.line_height=px(20.).into();
            let layout=RichTextLayout::shape_with_style(&spans(),px(1000.),&style,window.rem_size(),window);
            assert_eq!(layout.lines().len(),1);
            assert_eq!(layout.size().height,px(20.));
            let baseline=layout.lines()[0].baseline;
            for fragment in &layout.fragments {
                let actual=fragment.text_origin.y+(fragment.line_height-fragment.shaped.ascent-fragment.shaped.descent)/2.+fragment.shaped.ascent;
                assert!((f32::from(actual-baseline)).abs()<0.01);
            }
            assert_eq!(layout.fragments[1].shaped.font_size,px(12.));
            assert_eq!(layout.fragments[1].bounds.size.width,layout.fragments[1].shaped.width()+px(6.));
            assert_eq!(layout.fragments[1].bounds.size.height,layout.fragments[1].shaped.ascent+layout.fragments[1].shaped.descent+px(4.),"Inline backgrounds cover font metrics and padding, excluding line leading");
        });
    }
    #[crate::test]
    fn wrapping_and_hit_testing_share_utf8_source_coordinates(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
            let layout=RichTextLayout::shape(&spans(),px(80.),window);
            assert!(layout.lines().len()>1);
            for fragment in &layout.fragments {
                assert!(layout.text.is_char_boundary(fragment.range.start));
                assert!(layout.text.is_char_boundary(fragment.range.end));
                let index=layout.index_for_position(fragment.text_origin+point(px(0.1),fragment.line_height/2.));
                assert!(layout.text.is_char_boundary(index));
                assert!(index>=fragment.range.start&&index<=fragment.range.end);
            }
        });
    }
    #[crate::test]
    fn unchanged_content_and_width_reuse_the_same_layout(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
            let mut cache=RichTextLayoutCache::default();let spans=spans();
            let first=cache.measure(&spans,px(180.),window);
            for _ in 0..20 {assert!(Arc::ptr_eq(&first,&cache.measure(&spans,px(180.),window)));}
            assert_eq!(cache.measurements(),1);
            let narrow=cache.measure(&spans,px(80.),window);
            assert!(!Arc::ptr_eq(&first,&narrow));assert_eq!(cache.measurements(),2);
        });
    }
    #[crate::test]
    fn element_measures_inherited_style_and_preserves_geometry(cx:&mut TestAppContext){
        let window=cx.add_empty_window();
        let state=RichTextState::default();
        window.draw(point(px(12.),px(18.)),size(px(180.),px(200.)),|_,_|{
            div().w_full().text_size(px(18.)).line_height(px(26.)).text_color(crate::rgb(0x235678))
                .child(RichText::new("rich",[RichTextSpan::new("Inherited 日本 text wraps across lines")]).with_state(&state)).into_any_element()
        });
        let layout=state.layout().expect("Element must retain measured geometry");
        assert!(layout.lines().len()>1);
        assert!(layout.fragments.iter().all(|fragment|fragment.shaped.font_size==px(18.)));
        assert!(f32::from(layout.lines()[0].bounds.size.height-px(26.)).abs()<0.001);
        assert!(state.bounds().is_some());
        let measurements=state.0.borrow().cache.measurements();
        window.draw(point(px(12.),px(18.)),size(px(180.),px(200.)),|_,_|{
            div().w_full().text_size(px(18.)).line_height(px(26.)).text_color(crate::rgb(0x235678))
                .child(RichText::new("rich",[RichTextSpan::new("Inherited 日本 text wraps across lines")]).with_state(&state)).into_any_element()
        });
        assert_eq!(state.0.borrow().cache.measurements(),measurements,"An unchanged frame must reuse every layout probe");
    }
    #[crate::test]
    fn explicit_newlines_and_unicode_clusters_keep_source_ranges(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
            let spans=[RichTextSpan::new("日本 👨‍👩‍👧‍👦 office\n\nالعربية עברית\n")];
            let layout=RichTextLayout::shape(&spans,px(95.),window);
            assert!(layout.lines().len()>=4);
            assert_eq!(layout.lines().last().unwrap().range,spans[0].text.len()..spans[0].text.len());
            for line in layout.lines() {
                assert!(layout.text().is_char_boundary(line.range.start));
                assert!(layout.text().is_char_boundary(line.range.end));
                assert!(line.range.start<=line.range.end);
            }
        });
    }
    #[crate::test]
    fn inline_elements_wrap_atomically_and_share_the_text_baseline(cx:&mut TestAppContext){
        let window=cx.add_empty_window();let state=RichTextState::default();
        let child_bounds=std::rc::Rc::new(std::cell::Cell::new(None));
        window.draw(point(px(12.),px(18.)),size(px(65.),px(200.)),|_,_|{
            let observed=child_bounds.clone();
            div().w_full().text_size(px(13.)).line_height(px(20.)).child(
                RichText::new("inline-image",[
                    RichTextSpan::new("Before "),RichTextSpan::inline(size(px(40.),px(28.)),px(22.)),RichTextSpan::new(" after"),
                ]).with_state(&state).inline_element(1,
                    div().size_full().bg(crate::rgb(0x123456)).on_prepainted(move|bounds,_,_|observed.set(Some(bounds))),
                ),
            ).into_any_element()
        });
        let layout=state.layout().unwrap();let fragment=layout.fragments.iter().find(|fragment|fragment.span==1).unwrap();
        assert_eq!(fragment.range.len(),"\u{fffc}".len());
        assert_eq!(fragment.bounds.size,size(px(40.),px(28.)));
        assert!(layout.lines().len()>1);
        let bounds=child_bounds.get().expect("Inline element must prepaint");
        assert_eq!(bounds.origin,state.bounds().unwrap().origin+fragment.bounds.origin);
        assert_eq!(bounds.size,fragment.bounds.size);
        let line=layout.lines().iter().find(|line|line.fragments.contains(&layout.fragments.iter().position(|item|item.span==1).unwrap())).unwrap();
        assert!((f32::from(fragment.bounds.origin.y+px(22.)-line.baseline)).abs()<0.001);
    }
    #[crate::test]
    fn color_boundaries_use_one_upstream_shaping_operation(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
            let first=RichTextSpan::new("of");let mut second=RichTextSpan::new("fice AV");
            second.style.color=Some(crate::rgb(0x2376ab).into());
            let spans=[first,second];let layout=RichTextLayout::shape(&spans,px(1000.),window);
            let style=window.text_style();let mut second_style=style.clone();second_style.refine(&spans[1].style);
            let expected=window.text_system().shape_line("office AV".into(),style.font_size.to_pixels(window.rem_size()),&[style.to_run(2),second_style.to_run(7)],None);
            assert_eq!(layout.fragments.len(),1,"Color changes must not split a shaping group");
            assert_eq!(layout.fragments[0].shaped.width(),expected.width());
            assert_eq!(layout.fragments[0].shaped.runs.iter().flat_map(|run|run.glyphs.iter().map(|glyph|glyph.index)).collect::<Vec<_>>(),expected.runs.iter().flat_map(|run|run.glyphs.iter().map(|glyph|glyph.index)).collect::<Vec<_>>());
        });
    }
    #[crate::test]
    fn wrapped_backgrounds_slice_corners_and_zero_width_keeps_source(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
            let mut span=RichTextSpan::new("one two three four five");span.radius=px(4.);span.background=Some(crate::black());
            let layout=RichTextLayout::shape(&[span.clone()],px(45.),window);
            assert!(layout.fragments.len()>2);
            assert_eq!(layout.fragments.first().unwrap().corners.top_left,px(4.));
            assert_eq!(layout.fragments.first().unwrap().corners.top_right,px(0.));
            assert_eq!(layout.fragments.last().unwrap().corners.top_left,px(0.));
            assert_eq!(layout.fragments.last().unwrap().corners.top_right,px(4.));
            for fragment in &layout.fragments[1..layout.fragments.len()-1]{assert_eq!(fragment.corners,Corners::default());}
            let zero=RichTextLayout::shape(&[span],px(0.),window);
            assert_eq!(zero.text().as_ref(),"one two three four five");
            assert!(zero.size().height>px(0.));
        });
    }
    #[crate::test]
    fn constrained_inline_media_preserves_aspect_and_selection_bounds(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
            let mut image=RichTextSpan::inline(size(px(400.),px(200.)),px(200.));
            image.inline_box.as_mut().unwrap().max_width=Some(crate::relative(1.).into());
            let layout=RichTextLayout::shape(&[image],px(100.),window);
            assert_eq!(layout.fragments[0].bounds.size,size(px(100.),px(50.)));
            let selected=layout.bounds_for_range(0.."\u{fffc}".len());
            assert_eq!(selected.len(),1);
            assert_eq!(selected[0].size.width,px(100.));
            assert!(selected[0].size.height>=px(50.));
            assert!(layout.bounds_for_range(0..0).is_empty());
        });
    }
    #[crate::test]
    fn inherited_alignment_moves_text_and_hit_geometry_together(cx:&mut TestAppContext){
        let (_,cx)=cx.add_window_view(|_,_|Host);
        cx.update(|window,_|{
                let mut style=window.text_style();style.text_align=crate::TextAlign::Right;
                let layout=RichTextLayout::shape_with_style(&[RichTextSpan::new("Aligned")],px(200.),&style,window.rem_size(),window);
                let bounds=layout.bounds_for_range(0..7);
                assert!(bounds[0].left()>px(100.));
                assert!((f32::from(bounds[0].right()-px(200.))).abs()<0.01);
                assert_eq!(layout.index_for_position(bounds[0].origin),0);
        });
    }
}
