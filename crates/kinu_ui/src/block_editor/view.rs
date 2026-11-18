use super::projection::{BlockEditorError, EditableLeaf, Projection};
use super::{DocumentViewId, MarkdownDocument};
use crate::document_host::{DocumentHost, DocumentLeaf, DocumentLeafId};
use crate::editor_core::{EditorSnapshot, Selection};
use crate::{EditorSession, TextView, TextViewAppearance, TextViewState};
use gpui::{
    App, Context, ElementContextScope, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    IntoElement, Pixels, Refineable, Render, RenderOnce, RichTextAffinity, RichTextCaret,
    StyleRefinement, Subscription, Window, div, prelude::*, px,
};
use std::{ops::Range, rc::Rc};

#[derive(Clone)]
pub struct BlockTaskHandler(pub Rc<dyn Fn(&crate::TextViewNode, bool, &mut Window, &mut App)>);
impl PartialEq for BlockTaskHandler {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Current slash query and commands, with source-bound activation and one native input owner.
#[derive(Clone)]
pub struct SlashMenuFacts {
    pub id: gpui::ElementId,
    pub query: gpui::SharedString,
    pub commands: Vec<super::SlashCommand>,
    input: crate::CommandInputHost,
    activate: Rc<dyn Fn(&gpui::SharedString, &mut Window, &mut App)>,
}
impl SlashMenuFacts {
    pub fn present(
        &self,
        command: crate::Command<gpui::SharedString>,
        item: impl Fn(&super::SlashCommand) -> crate::CommandItem<gpui::SharedString>,
    ) -> gpui::AnyElement {
        let activate = self.activate.clone();
        let mut command = command
            .external_input(self.input.clone())
            .accessibility_label("Insert block")
            .on_activate(move |id, window, cx| activate(id, window, cx));
        for entry in &self.commands {
            command = command.item(item(entry).keywords(entry.keywords.clone()));
        }
        command.into_any_element()
    }
}
type SlashRenderer = Rc<dyn Fn(&SlashMenuFacts, &mut Window, &mut App) -> gpui::AnyElement>;
/// Identity, semantic label and focus for a Markdown block or list-item control.
#[derive(Clone)]
pub struct BlockHandleFacts {
    pub id: gpui::ElementId,
    pub index: usize,
    /// Source range for an individual list item; absent for a top-level block.
    pub list_item: Option<Range<usize>>,
    /// Parent source range and sibling position for a list-item control.
    pub list_position: Option<(Range<usize>, usize)>,
    pub label: gpui::SharedString,
    pub focus: FocusHandle,
    /// Pointer hover or keyboard focus makes the handle interactive.
    pub visible: bool,
}
#[derive(Clone)]
struct BlockDrag {
    owner: gpui::EntityId,
    revision: u64,
    index: usize,
    facts: BlockHandleFacts,
}
type HandleRenderer = Rc<dyn Fn(&BlockHandleFacts, &mut Window, &mut App) -> gpui::AnyElement>;
#[derive(Clone, Default, PartialEq)]
enum HandlePresentation { #[default] Immediate, Animated }
#[derive(Clone, Default)]
struct Controls {
    handle: Option<HandleRenderer>,
    handle_presentation: HandlePresentation,
    preview: Option<HandleRenderer>,
    gutter: Option<Pixels>,
    indicator: Option<Hsla>,
    slash: Option<SlashRenderer>,
}
struct BlockDragPreview {
    facts: BlockHandleFacts,
    render: Option<HandleRenderer>,
}
impl Render for BlockDragPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.render {
            Some(render) => render(&self.facts, window, cx),
            None => div().child(self.facts.label.clone()).into_any_element(),
        }
    }
}
gpui::actions!(
    block_editor,
    [
        NextCell,
        PreviousCell,
        MoveBlockUp,
        MoveBlockDown,
        ToggleBold,
        ToggleItalic,
        ToggleStrike,
        ToggleCode,
        IndentList,
        OutdentList,
        IndentCode,
        OutdentCode,
        ExtendBlocksUp,
        ExtendBlocksDown
    ]
);
struct CellBindings;
impl gpui::Global for CellBindings {}

type DocumentRenderer = Rc<
    dyn Fn(
        &Entity<TextViewState>,
        DocumentHost,
        Option<BlockTaskHandler>,
        &mut Window,
        &mut App,
    ) -> gpui::AnyElement,
>;
#[derive(Clone, Default)]
struct Presentation {
    style: StyleRefinement,
    appearance: Rc<TextViewAppearance>,
    height: Option<Pixels>,
    renderer: Option<DocumentRenderer>,
    selection: Option<Hsla>,
    caret: Option<Hsla>,
    controls: Rc<Controls>,
    placeholder: Option<(gpui::SharedString, Hsla)>,
    block_placeholders: Vec<(super::MarkdownBlockKind, gpui::SharedString, Hsla)>,
}
impl PartialEq for Presentation {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.controls, &other.controls)
            && self.style == other.style
            && Rc::ptr_eq(&self.appearance, &other.appearance)
            && self.height == other.height
            && self.selection == other.selection
            && self.placeholder == other.placeholder
            && self.block_placeholders == other.block_placeholders
            && self.caret == other.caret
            && match (&self.renderer, &other.renderer) {
                (None, None) => true,
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                _ => false,
            }
    }
}
/// Rich editing of a shared Markdown source. The app owns the session and state;
/// editable components supply the same document presentation as TextView.
#[derive(IntoElement)]
pub struct BlockEditor {
    state: Entity<BlockEditorState>,
    presentation: Presentation,
}
impl BlockEditor {
    pub fn new(state: &Entity<BlockEditorState>) -> Self {
        Self {
            state: state.clone(),
            presentation: Presentation::default(),
        }
    }
    pub fn appearance(mut self, appearance: TextViewAppearance) -> Self {
        self.presentation.appearance = Rc::new(appearance);
        self
    }
    pub fn viewport_height(mut self, height: Pixels) -> Self {
        assert!(
            height > px(0.),
            "BlockEditor viewport height must be positive"
        );
        self.presentation.height = Some(height);
        self
    }
    pub fn selection_color(mut self, color: Hsla) -> Self {
        self.presentation.selection = Some(color);
        self
    }
    pub fn caret_color(mut self, color: Hsla) -> Self {
        self.presentation.caret = Some(color);
        self
    }
    /// Paints default guidance for the active empty paragraph or list item without adding text.
    pub fn placeholder(mut self, text: impl Into<gpui::SharedString>, color: Hsla) -> Self {
        self.presentation.placeholder = Some((text.into(), color));
        self
    }
    /// Sets paragraph or list guidance by semantic kind without changing document text.
    pub fn placeholder_for(mut self, kind: super::MarkdownBlockKind, text: impl Into<gpui::SharedString>, color: Hsla) -> Self {
        assert!(matches!(kind, super::MarkdownBlockKind::Paragraph | super::MarkdownBlockKind::BulletList | super::MarkdownBlockKind::NumberedList | super::MarkdownBlockKind::TaskList), "Guidance requires a paragraph or list kind");
        self.presentation.block_placeholders.retain(|(existing, _, _)| existing != &kind);
        self.presentation.block_placeholders.push((kind, text.into(), color));
        self
    }
    pub fn slash_menu(
        mut self,
        render: impl Fn(&SlashMenuFacts, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.presentation.controls).slash = Some(Rc::new(render));
        self
    }
    pub fn drag_handle(
        mut self,
        render: impl Fn(&BlockHandleFacts, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.presentation.controls).handle = Some(Rc::new(render));
        self
    }
    /// Lets a source-owned renderer animate visibility while retaining native hit testing.
    pub fn animated_drag_handle(
        self,
        render: impl Fn(&BlockHandleFacts, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        let mut editor=self.drag_handle(render);
        Rc::make_mut(&mut editor.presentation.controls).handle_presentation=HandlePresentation::Animated;
        editor
    }
    pub fn drag_preview(
        mut self,
        render: impl Fn(&BlockHandleFacts, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.presentation.controls).preview = Some(Rc::new(render));
        self
    }
    pub fn block_gutter(mut self, width: Pixels) -> Self {
        assert!(width > px(0.), "Block gutter must be positive");
        Rc::make_mut(&mut self.presentation.controls).gutter = Some(width);
        self
    }
    pub fn drop_indicator_color(mut self, color: Hsla) -> Self {
        Rc::make_mut(&mut self.presentation.controls).indicator = Some(color);
        self
    }
    pub fn document_renderer(
        mut self,
        renderer: impl Fn(
            &Entity<TextViewState>,
            DocumentHost,
            Option<BlockTaskHandler>,
            &mut Window,
            &mut App,
        ) -> gpui::AnyElement
        + 'static,
    ) -> Self {
        self.presentation.renderer = Some(Rc::new(renderer));
        self
    }
}
impl Styled for BlockEditor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.presentation.style
    }
}
impl RenderOnce for BlockEditor {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        ElementContextScope::new(self.presentation, self.state)
    }
}

pub struct BlockEditorState {
    pub(super) tab_size: crate::EditorTabSize,
    pub(super) document_selection: super::DocumentSelection,
    pub(super) selection_bookmarks: std::collections::BTreeMap<
        crate::editor_core::HistoryEntryId,
        (super::DocumentSelection, super::DocumentSelection),
    >,
    pub(super) commands: std::collections::BTreeMap<gpui::SharedString, super::RegisteredCommand>,
    pub(super) command_checks: std::cell::RefCell<Option<super::commands::CommandChecks>>,
    drag_viewport: Option<gpui::Bounds<Pixels>>,
    drag_frame: Option<std::time::Instant>,
    handle_focus: std::collections::BTreeMap<usize, FocusHandle>,
    pending_handle_focus: Option<usize>,
    reveal_requested: bool,
    drop_target: Option<usize>,
    list_drop_target: Option<(Range<usize>, super::ListItemEdge)>,
    list_drag: Option<Range<usize>>,
    pub(super) hovered_item: Option<usize>,
    hovered_block: Option<usize>,
    pending_item_focus: Option<usize>,
    item_focus: std::collections::BTreeMap<usize, FocusHandle>,
    item_nodes: Rc<std::collections::BTreeMap<usize, super::transforms::ListItemInfo>>,
    pub(super) item_bounds: Rc<
        std::cell::RefCell<std::collections::BTreeMap<usize, (Range<usize>, gpui::Bounds<Pixels>)>>,
    >,
    drag_position: Option<gpui::Point<Pixels>>,
    block_bounds: Rc<std::cell::RefCell<std::collections::BTreeMap<usize, gpui::Bounds<Pixels>>>>,
    pub(super) slash_commands: Vec<super::projection::SlashCommand>,
    pub(super) slash_dismissed: Option<DocumentLeafId>,
    pub(super) slash_input: crate::CommandInputHost,
    pub(super) session: EditorSession<MarkdownDocument>,
    pub(super) view: DocumentViewId,
    pub(super) projection: Projection,
    pub(super) text_view: Entity<TextViewState>,
    pub(super) focus: FocusHandle,
    pub(super) active: Option<DocumentLeafId>,
    pub(super) affinity: RichTextAffinity,
    pub(super) frame: Option<DocumentHost>,
    pub(super) selecting: bool,
    pub(super) read_only: bool,
    pub(super) disabled: bool,
    blink: Option<gpui::Task<()>>,
    caret_visible: bool,
    pub(super) preferred_x: Option<Pixels>,
    pub(super) last_error: Option<BlockEditorError>,
    pub(super) label: gpui::SharedString,
    _focus_subscriptions: Vec<Subscription>,
    _observer: Subscription,
    _release: Subscription,
}
fn list_item_index(projection: &Projection) -> Rc<std::collections::BTreeMap<usize, super::transforms::ListItemInfo>> {
    Rc::new(projection.list_items().into_iter().map(|item| (item.source.start, item)).collect())
}

impl BlockEditorState {
    pub fn new(
        session: EditorSession<MarkdownDocument>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Self, BlockEditorError> {
        crate::input::ensure_input_command_bindings(cx);
        if !cx.has_global::<CellBindings>() {
            cx.bind_keys([
                gpui::KeyBinding::new("alt-up", MoveBlockUp, Some("KinuBlockHandle")),
                gpui::KeyBinding::new("alt-down", MoveBlockDown, Some("KinuBlockHandle")),
                gpui::KeyBinding::new("tab", NextCell, Some("KinuBlockCell")),
                gpui::KeyBinding::new("shift-tab", PreviousCell, Some("KinuBlockCell")),
            ]);
            let primary = if cfg!(target_os = "macos") {
                "cmd"
            } else {
                "ctrl"
            };
            cx.bind_keys([
                gpui::KeyBinding::new(&format!("{primary}-b"), ToggleBold, Some("KinuBlockEditor")),
                gpui::KeyBinding::new(
                    &format!("{primary}-i"),
                    ToggleItalic,
                    Some("KinuBlockEditor"),
                ),
                gpui::KeyBinding::new(
                    &format!("{primary}-shift-x"),
                    ToggleStrike,
                    Some("KinuBlockEditor"),
                ),
                gpui::KeyBinding::new(&format!("{primary}-e"), ToggleCode, Some("KinuBlockEditor")),
                gpui::KeyBinding::new("tab", IndentList, Some("KinuBlockList")),
                gpui::KeyBinding::new("shift-tab", OutdentList, Some("KinuBlockList")),
                gpui::KeyBinding::new("tab", IndentCode, Some("KinuBlockCode")),
                gpui::KeyBinding::new("shift-tab", OutdentCode, Some("KinuBlockCode")),
                gpui::KeyBinding::new("alt-up", MoveBlockUp, Some("KinuBlockEditor")),
                gpui::KeyBinding::new("alt-down", MoveBlockDown, Some("KinuBlockEditor")),
                gpui::KeyBinding::new("alt-shift-up", ExtendBlocksUp, Some("KinuBlockEditor")),
                gpui::KeyBinding::new("alt-shift-down", ExtendBlocksDown, Some("KinuBlockEditor")),
            ]);
            cx.set_global(CellBindings);
        }
        let snapshot = session.read(|document| document.snapshot())?;
        let projection = Projection::parse(&snapshot, None)?;
        let view = session.update(cx, |document| Ok(document.attach_view()))?;
        let text_view = cx.new(|cx| {
            let mut view = TextViewState::markdown("", cx);
            view.set_document(projection.document.clone(), cx);
            view
        });
        let observer = session.observe(cx, |state, _, cx| {
            if let Err(error) = state.refresh(cx) {
                state.record_error(error, cx);
            }
        });
        let release_session = session.clone();
        let release = cx.on_release(move |_, cx| {
            release_session
                .update(cx, |document| document.detach_view(view))
                .expect("A registered BlockEditor view must release from its document");
        });
        let focus = cx.focus_handle();
        let enter = cx.on_focus(&focus, window, |_, _, cx| cx.notify());
        let exit = cx.on_blur(&focus, window, |state: &mut Self, _, cx| {
            state.slash_input.disconnect();
            state.reveal_requested = false;
            cx.notify();
        });
        let slash_input = crate::CommandInputHost::new(
            focus.clone(),
            format!("block-editor-owner-{:?}", cx.entity_id()),
        );
        let item_nodes = list_item_index(&projection);
        Ok(Self {
            tab_size: crate::EditorTabSize::default(),
            document_selection: super::DocumentSelection::Text,
            selection_bookmarks: std::collections::BTreeMap::new(),
            commands: std::collections::BTreeMap::new(),
            command_checks: std::cell::RefCell::new(None),
            session,
            view,
            projection,
            text_view,
            focus,
            drag_viewport: None,
            drag_frame: None,
            handle_focus: std::collections::BTreeMap::new(),
            pending_handle_focus: None,
            reveal_requested: false,
            drop_target: None,
            list_drop_target: None,
            list_drag: None,
            hovered_item: None,
            hovered_block: None,
            pending_item_focus: None,
            item_focus: Default::default(),
            item_nodes,
            item_bounds: Rc::default(),
            drag_position: None,
            block_bounds: Rc::default(),
            slash_commands: super::projection::SlashCommand::standard(),
            slash_dismissed: None,
            slash_input,
            active: None,
            affinity: RichTextAffinity::Downstream,
            frame: None,
            selecting: false,
            read_only: false,
            disabled: false,
            blink: None,
            caret_visible: true,
            preferred_x: None,
            last_error: None,
            label: "Markdown editor".into(),
            _focus_subscriptions: vec![enter, exit],
            _observer: observer,
            _release: release,
        })
    }
    #[cfg(feature = "syntax")]
    pub fn set_languages(
        &mut self,
        languages: std::sync::Arc<crate::syntax::LanguageRegistry>,
        cx: &mut Context<Self>,
    ) {
        self.text_view
            .update(cx, |view, cx| view.set_languages(languages, cx));
        cx.notify();
    }
    pub fn snapshot(&self) -> Result<EditorSnapshot, BlockEditorError> {
        Ok(self.session.read(|document| document.snapshot())?)
    }
    pub fn session(&self) -> EditorSession<MarkdownDocument> {
        self.session.clone()
    }
    pub fn slash_commands(&self) -> &[super::projection::SlashCommand] {
        &self.slash_commands
    }
    pub fn set_slash_commands(
        &mut self,
        commands: Vec<super::projection::SlashCommand>,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        let mut ids = std::collections::HashSet::new();
        for command in &commands {
            if command.id.is_empty() || command.label.is_empty() || !ids.insert(command.id.clone())
            {
                return Err(BlockEditorError::Command(format!(
                    "Slash commands require nonempty unique IDs and labels: {}",
                    command.id
                )));
            }
            if let super::projection::MarkdownBlockKind::Heading(level) = command.kind
                && !(1..=6).contains(&level)
            {
                return Err(BlockEditorError::Command(format!(
                    "Slash heading level {level} is outside 1..=6"
                )));
            }
        }
        self.slash_commands = commands;
        cx.notify();
        Ok(())
    }
    pub fn slash_query(&self) -> Result<Option<gpui::SharedString>, BlockEditorError> {
        Ok(self.current_slash()?.map(|matched| matched.query))
    }
    pub(super) fn current_slash(
        &self,
    ) -> Result<Option<super::projection::SlashMatch>, BlockEditorError> {
        if self.read_only
            || self.disabled
            || self
                .session
                .read(|document| document.composition_owner())?
                .is_some()
        {
            return Ok(None);
        }
        let matched = self
            .projection
            .slash_match(self.active_leaf()?, self.selection()?)?;
        Ok(matched.filter(|matched| self.slash_dismissed != Some(matched.leaf)))
    }
    pub fn dismiss_slash(&mut self, cx: &mut Context<Self>) -> Result<(), BlockEditorError> {
        self.slash_dismissed = self.current_slash()?.map(|matched| matched.leaf);
        self.slash_input.disconnect();
        cx.notify();
        Ok(())
    }
    pub fn last_error(&self) -> Option<&BlockEditorError> {
        self.last_error.as_ref()
    }
    pub fn set_accessibility_label(
        &mut self,
        label: impl Into<gpui::SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.label = label.into();
        cx.notify();
    }
    pub fn set_read_only(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.read_only = value;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    pub fn set_disabled(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.disabled = value;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    pub(super) fn selection(&self) -> Result<Selection, BlockEditorError> {
        Ok(self
            .session
            .read(|document| document.selection(self.view))??)
    }
    pub(super) fn active_leaf(&self) -> Result<&EditableLeaf, BlockEditorError> {
        let selection = self.selection()?;
        self.active
            .and_then(|id| {
                self.projection.leaves.iter().find(|leaf| {
                    leaf.id == id
                        && leaf.source.start <= selection.head
                        && selection.head <= leaf.source.end.max(leaf.map.source_range().end)
                })
            })
            .or_else(|| self.projection.at_source(selection.head))
            .ok_or_else(|| BlockEditorError::Command("Document has no editable leaf".into()))
    }
    fn block_facts(
        &mut self,
        source: &Range<usize>,
        cx: &mut Context<Self>,
    ) -> Option<BlockHandleFacts> {
        if self.read_only || self.disabled {
            return None;
        }
        let blocks = self.projection.movable_blocks();
        let index = blocks
            .iter()
            .position(|node| node.source_range.as_ref() == Some(source))?;
        if matches!(blocks[index].kind, crate::TextViewNodeKind::List { .. }) {
            return None;
        }
        let label = match blocks[index].kind {
            crate::TextViewNodeKind::Heading(_) => "Heading",
            crate::TextViewNodeKind::List { .. } => "List",
            crate::TextViewNodeKind::Table { .. } => "Table",
            crate::TextViewNodeKind::Code { .. } => "Code block",
            crate::TextViewNodeKind::BlockQuote => "Quote",
            crate::TextViewNodeKind::Rule => "Divider",
            _ => "Text",
        };
        let focus = self
            .handle_focus
            .entry(index)
            .or_insert_with(|| cx.focus_handle())
            .clone();
        Some(BlockHandleFacts {
            id: format!("block-handle-{:?}-{index}", cx.entity_id()).into(),
            index,
            list_item: None,
            list_position: None,
            label: label.into(),
            visible: false,
            focus,
        })
    }
    fn update_drop_target(&mut self, position: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        self.drag_position = Some(position);
        if let Some(source) = &self.list_drag {
            let items = self.projection.list_items();
            let parent = items
                .iter()
                .find(|item| item.source == *source)
                .map(|item| item.parent.clone());
            let measured = self.item_bounds.borrow();
            let target = parent.and_then(|parent| {
                items
                    .iter()
                    .filter(|item| std::sync::Arc::ptr_eq(&item.parent, &parent))
                    .filter_map(|item| measured.get(&item.source.start))
                    .min_by(|(_, a), (_, b)| {
                        crate::document_host::bounds_distance(*a, position)
                            .total_cmp(&crate::document_host::bounds_distance(*b, position))
                    })
                    .map(|(range, bounds)| {
                        (
                            range.clone(),
                            if position.y < bounds.center().y {
                                super::ListItemEdge::Before
                            } else {
                                super::ListItemEdge::After
                            },
                        )
                    })
            });
            if self.list_drop_target != target {
                self.list_drop_target = target;
                cx.notify();
            }
            return;
        }
        let bounds = self.block_bounds.borrow();
        let target = bounds
            .iter()
            .min_by(|(_, a), (_, b)| {
                crate::document_host::bounds_distance(**a, position)
                    .total_cmp(&crate::document_host::bounds_distance(**b, position))
            })
            .map(|(index, bounds)| *index + usize::from(position.y >= bounds.center().y));
        if self.drop_target != target {
            self.drop_target = target;
            cx.notify();
        }
    }
    fn list_drag_source(&self, source: &Range<usize>) -> Result<Range<usize>, BlockEditorError> {
        if matches!(
            self.document_selection,
            super::DocumentSelection::ListItems { .. }
        ) {
            let (parent, selected) = self.projection.list_selection(&self.document_selection)?;
            if parent.children[selected]
                .iter()
                .any(|item| item.source_range.as_ref() == Some(source))
            {
                return self
                    .projection
                    .list_selection_source(&self.document_selection);
            }
        }
        Ok(source.clone())
    }
    pub(super) fn move_item_adjacent(
        &mut self,
        source: &Range<usize>,
        direction: super::selection::BlockMovement,
        revision: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        let items = self.projection.list_items();
        let item = items
            .iter()
            .find(|item| item.source == *source)
            .ok_or_else(|| {
                BlockEditorError::Command(format!("List item {source:?} no longer exists"))
            })?;
        let moved_source = self.list_drag_source(source)?;
        let selected = items
            .iter()
            .filter(|candidate| {
                std::sync::Arc::ptr_eq(&candidate.parent, &item.parent)
                    && moved_source.start <= candidate.source.start
                    && candidate.source.end <= moved_source.end
            })
            .map(|item| item.index)
            .collect::<Vec<_>>();
        let first = *selected
            .first()
            .ok_or_else(|| BlockEditorError::Command("List move has no selected item".into()))?;
        let last = *selected.last().expect("Selected list is nonempty");
        let (index, edge) = match direction {
            super::selection::BlockMovement::Previous => {
                (first.checked_sub(1), super::ListItemEdge::Before)
            }
            super::selection::BlockMovement::Next => (Some(last + 1), super::ListItemEdge::After),
        };
        if let Some(target) = index
            .and_then(|index| item.parent.children.get(index))
            .and_then(|node| node.source_range.clone())
        {
            self.execute(
                revision,
                super::DocumentCommand::MoveListItem {
                    source: moved_source,
                    target,
                    edge,
                },
                window,
                cx,
            )?;
            self.pending_item_focus = Some(self.selection()?.head);
        }
        Ok(())
    }
    fn move_handle_up(
        &mut self,
        index: usize,
        revision: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self
            .document_selection
            .blocks()
            .is_some_and(|range| range.contains(&index))
        {
            return self.move_active_blocks(super::selection::BlockMovement::Previous, window, cx);
        }
        if let Some(before) = index.checked_sub(1) {
            self.move_block(revision, index, before, window, cx)?;
            self.pending_handle_focus = Some(before);
            cx.notify();
        }
        Ok(())
    }
    fn move_handle_down(
        &mut self,
        index: usize,
        revision: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self
            .document_selection
            .blocks()
            .is_some_and(|range| range.contains(&index))
        {
            return self.move_active_blocks(super::selection::BlockMovement::Next, window, cx);
        }
        if index + 1 < self.projection.movable_blocks().len() {
            self.move_block(revision, index, index + 2, window, cx)?;
            self.pending_handle_focus = Some(index + 1);
            cx.notify();
        }
        Ok(())
    }
    pub(super) fn cancel_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !cx.stop_active_drag(window) {
            return false;
        }
        self.drop_target = None;
        self.drag_position = None;
        self.drag_frame = None;
        cx.notify();
        true
    }
    /// Explicit navigation can target a block outside the virtualized layout.
    pub(super) fn reveal_source_selection(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if !self.reveal_requested {
            let source = self.active_leaf()?.source.clone();
            self.text_view.update(cx, |view, _| {
                let Some(index) = view.row_for_source(&source) else { return; };
                let list = view.scroll_handle();
                if list.bounds_for_item(index).is_none() {
                    list.scroll_to(gpui::ListOffset {
                        item_ix: index,
                        offset_in_item: px(0.),
                    });
                }
            });
        }
        self.reveal_selection(cx)
    }
    /// Editing preserves the viewport until the current caret has been measured.
    pub(super) fn reveal_selection(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.caret_visible = true;
        let source = self.active_leaf()?.source.clone();
        self.reveal_requested = true;
        self.text_view.update(cx, |view, cx| view.measure_source(&source, cx));
        Ok(())
    }
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) -> Result<(), BlockEditorError> {
        let snapshot = self.snapshot()?;
        if snapshot.revision() != self.projection.revision {
            self.preferred_x = None;
            self.document_selection = super::DocumentSelection::Text;
            let projection =
                Projection::parse_at(&snapshot, Some(&self.projection), self.selection()?.head)?;
            self.text_view.update(cx, |view, cx| {
                view.set_document(projection.document.clone(), cx)
            });
            self.item_nodes = list_item_index(&projection);
            self.projection = projection;
            if self.slash_dismissed.is_some_and(|id| {
                !self
                    .projection
                    .leaves
                    .iter()
                    .any(|leaf| leaf.id == id && leaf.map.text().starts_with('/'))
            }) {
                self.slash_dismissed = None;
            }
            self.frame = None;
            self.last_error = None;
            cx.notify();
        }
        Ok(())
    }
    pub(super) fn record_error(&mut self, error: BlockEditorError, cx: &mut Context<Self>) {
        self.frame = None;
        self.last_error = Some(error.clone());
        cx.emit(error);
        cx.notify();
    }
    pub(super) fn local_selection(
        &self,
        leaf: &EditableLeaf,
    ) -> Result<Range<usize>, BlockEditorError> {
        if let super::DocumentSelection::Cells {
            table,
            anchor,
            head,
        } = self.document_selection
        {
            let blocks = self.projection.movable_blocks();
            let selected = blocks.get(table).is_some_and(|node| {
                node.children.iter().enumerate().any(|(row, line)| {
                    row >= anchor.row.min(head.row)
                        && row <= anchor.row.max(head.row)
                        && line.children.iter().enumerate().any(|(column, cell)| {
                            column >= anchor.column.min(head.column)
                                && column <= anchor.column.max(head.column)
                                && std::sync::Arc::ptr_eq(cell, &leaf.node)
                        })
                })
            });
            return Ok(if selected {
                0..leaf.map.text().len()
            } else {
                0..0
            });
        }
        let selection = self.selection()?;
        let range = selection.anchor.min(selection.head)..selection.anchor.max(selection.head);
        let position = |offset: usize, bias| -> Result<usize, BlockEditorError> {
            Ok(if offset <= leaf.source.start {
                0
            } else if offset >= leaf.source.end {
                leaf.map.text().len()
            } else {
                leaf.map
                    .display_position(super::projection::SourceByte(offset), bias)?
                    .0
            })
        };
        Ok(
            position(range.start, super::projection::BoundaryBias::After)?
                ..position(range.end, super::projection::BoundaryBias::Before)?,
        )
    }
}
impl EventEmitter<BlockEditorError> for BlockEditorState {}
impl Focusable for BlockEditorState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for BlockEditorState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.blink.is_none() && self.focus.is_focused(window) {
            self.blink = Some(crate::input::spawn_cursor_blink(
                window,
                cx,
                |state, window, cx| {
                    if !state.focus.is_focused(window) {
                        state.blink = None;
                        state.caret_visible = true;
                        return false;
                    }
                    state.caret_visible = !state.caret_visible;
                    cx.notify();
                    true
                },
            ));
        }
        if !cx.has_active_drag() {
            self.list_drag = None;
            self.list_drop_target = None;
            self.drop_target = None;
            self.drag_position = None;
            self.drag_frame = None;
        }
        if let Some((position, bounds)) = self.drag_position.zip(self.drag_viewport) {
            let now = std::time::Instant::now();
            let elapsed = self.drag_frame.map_or(1. / 60., |previous| {
                now.duration_since(previous).as_secs_f32()
            });
            self.drag_frame = Some(now);
            let delta = crate::scroll_area::pointer_scroll_delta(
                position.y,
                bounds.top(),
                bounds.bottom(),
                elapsed,
            );
            if delta != px(0.) {
                self.text_view.update(cx, |view, cx| {
                    view.scroll_handle().scroll_by(delta);
                    cx.notify();
                });
                window.request_animation_frame();
                cx.notify();
            }
            self.update_drop_target(position, cx);
        }
        let item_nodes = self.item_nodes.clone();
        self.item_focus.retain(|start, _| item_nodes.contains_key(start));
        self.item_bounds.borrow_mut().clear();
        self.block_bounds.borrow_mut().clear();
        let block_count = self.projection.movable_blocks().len();
        self.handle_focus.retain(|index, _| *index < block_count);
        let config = window
            .element_context::<Presentation>()
            .cloned()
            .expect("BlockEditor presentation scope");
        if let Some(error) = &self.last_error
            && self
                .snapshot()
                .is_ok_and(|snapshot| snapshot.revision() != self.projection.revision)
        {
            return div()
                .id("block-editor-error")
                .role(gpui::Role::Alert)
                .child(error.to_string())
                .into_any_element();
        }
        let selection = self
            .selection()
            .expect("Mounted BlockEditor has a registered selection");
        let active = self
            .active_leaf()
            .expect("Document includes an editable tail")
            .id;
        let marked = self
            .session
            .read(|document| document.view_snapshot(self.view))
            .expect("Session must remain readable")
            .expect("View must remain registered")
            .marked();
        let leaves = self
            .projection
            .leaves
            .iter()
            .map(|leaf| {
                let range = if matches!(self.document_selection, super::DocumentSelection::Text) {
                    self.local_selection(leaf)
                        .expect("Source selection is valid for its projection")
                } else {
                    0..0
                };
                let head = leaf
                    .map
                    .display_position(
                        super::projection::SourceByte(
                            selection
                                .head
                                .clamp(leaf.map.source_range().start, leaf.map.source_range().end),
                        ),
                        super::projection::BoundaryBias::Before,
                    )
                    .expect("Clamped source position is valid")
                    .0;
                let marked = marked.as_ref().and_then(|marked| {
                    let start = marked.start.max(leaf.map.source_range().start);
                    let end = marked.end.min(leaf.map.source_range().end);
                    if start >= end {
                        return None;
                    }
                    Some(
                        leaf.map
                            .display_position(
                                super::projection::SourceByte(start),
                                super::projection::BoundaryBias::After,
                            )
                            .ok()?
                            .0
                            ..leaf
                                .map
                                .display_position(
                                    super::projection::SourceByte(end),
                                    super::projection::BoundaryBias::Before,
                                )
                                .ok()?
                                .0,
                    )
                });
                DocumentLeaf {
                    id: leaf.id,
                    source: leaf.source.clone(),
                    selection: range,
                    marked,
                    caret: if active == leaf.id
                        && selection.anchor == selection.head
                        && !self.disabled
                        && self.caret_visible
                    {
                        Some(RichTextCaret {
                            index: head,
                            affinity: self.affinity,
                        })
                    } else {
                        None
                    },
                }
            })
            .collect();
        let host = DocumentHost::new(
            self.projection.revision,
            self.focus.clone(),
            leaves,
            config
                .selection
                .unwrap_or_else(|| window.text_style().color.opacity(0.25)),
            config.caret.unwrap_or(window.text_style().color),
        );
        let owner = cx.entity().downgrade();
        let controls = config.controls.clone();
        let selection_color = config
            .selection
            .unwrap_or_else(|| window.text_style().color.opacity(0.25));
        let cell_owner = cx.entity().downgrade();
        let cell_color = config
            .selection
            .unwrap_or_else(|| window.text_style().color.opacity(0.25));
        let host=host.cell_frame(move|source,content,_,cx|{
            let Some(owner)=cell_owner.upgrade() else{return content;};
            let state=owner.read(cx);let Some((table,position))=state.projection.cell_at_source(source)else{return content;};
            let revision=state.projection.revision;
            let selected=matches!(state.document_selection,super::DocumentSelection::Cells{table:active,anchor,head} if active==table&&position.row>=anchor.row.min(head.row)&&position.row<=anchor.row.max(head.row)&&position.column>=anchor.column.min(head.column)&&position.column<=anchor.column.max(head.column));
            let click=owner.downgrade();
            div().w_full().min_w_0().when(selected,|cell|cell.bg(cell_color)).child(content).on_mouse_down(gpui::MouseButton::Left,move|event,window,cx|{
                if !event.modifiers.alt {return;}
                if let Some(owner)=click.upgrade(){owner.update(cx,|state,cx|{
                    let anchor=if event.modifiers.shift {match state.document_selection{super::DocumentSelection::Cells{table:active,anchor,..} if active==table=>anchor,_=>position}}else{position};
                    if let Err(error)=state.select_cells(revision,table,anchor,position,window,cx){state.record_error(error,cx);}
                });}
                window.prevent_default();cx.stop_propagation();
            }).into_any_element()
        });
        let item_owner = owner.clone();
        let item_controls = controls.clone();
        let host = host.list_item_frame(move |source, layout, content, window, cx| {
            let Some(owner) = item_owner.upgrade() else {
                return content;
            };
            let facts = owner.update(cx, |state, cx| {
                if state.read_only || state.disabled {
                    return None;
                }
                let item = item_nodes
                    .get(&source.start)
                    .filter(|item| item.source == *source)?;
                let focus = state
                    .item_focus
                    .entry(source.start)
                    .or_insert_with(|| cx.focus_handle())
                    .clone();
                Some(BlockHandleFacts {
                    id: format!("list-item-handle-{:?}-{}", cx.entity_id(), source.start).into(),
                    index: item.top_level,
                    list_item: Some(source.clone()),
                    list_position: Some((item.parent.source_range.clone()?, item.index)),
                    label: "List item".into(),
                    visible: false,
                    focus,
                })
            });
            match facts {
                Some(facts) => block_frame(
                    &owner,
                    facts,
                    content,
                    item_controls.clone(),
                    layout,
                    selection_color,
                    window,
                    cx,
                ),
                None => content,
            }
        });
        let guidance = Some(self.active_leaf().expect("Mounted document has an editable leaf")).filter(|leaf| {
            !self.read_only && !self.disabled && self.focus.is_focused(window)
                && leaf.map.text().is_empty()
                && matches!(leaf.kind, super::projection::LeafKind::Paragraph | super::projection::LeafKind::Tail)
        }).and_then(|leaf| {
            let item = self.item_nodes.values()
                .filter(|item| item.source.start <= leaf.source.start && leaf.source.end <= item.source.end)
                .min_by_key(|item| item.source.len());
            let kind = match item {
                Some(item) if matches!(item.parent.children[item.index].kind, crate::TextViewNodeKind::ListItem { checked: Some(_) }) => super::MarkdownBlockKind::TaskList,
                Some(item) if matches!(item.parent.kind, crate::TextViewNodeKind::List { start: Some(_) }) => super::MarkdownBlockKind::NumberedList,
                Some(_) => super::MarkdownBlockKind::BulletList,
                None => super::MarkdownBlockKind::Paragraph,
            };
            config.block_placeholders.iter().find(|(candidate, _, _)| candidate == &kind)
                .map(|(_, text, color)| (text.clone(), *color))
                .or_else(|| config.placeholder.clone())
                .map(|guidance| (leaf.source.clone(), guidance))
        });
        let top_sources = self.projection.document.blocks().iter()
            .filter_map(|node| node.source_range.as_ref().map(|range| (range.start, range.end)))
            .collect::<std::collections::BTreeSet<_>>();
        let host = host.block_frame_with_layout(move |source, layout, content, window, cx| {
            let Some(state) = owner.upgrade() else { return content; };
            let top_level = top_sources.contains(&(source.start, source.end));
            let guidance = guidance.as_ref().filter(|(active, _)| active == source)
                .map(|(_, guidance)| guidance.clone());
            if !top_level {
                return match guidance {
                    Some(guidance) => block_body(content, px(0.), Some(guidance)).into_any_element(),
                    None => content,
                };
            }
            let index = state
                .read(cx)
                .projection
                .movable_blocks()
                .iter()
                .position(|node| node.source_range.as_ref() == Some(source));
            let selected = index.is_some_and(|index| {
                state
                    .read(cx)
                    .document_selection
                    .blocks()
                    .is_some_and(|range| range.contains(&index))
            });
            let content = block_selection(content, selected.then_some(selection_color));
            let content = block_body(content, controls.gutter.unwrap_or(px(28.)), guidance);
            let facts = state.update(cx, |state, cx| state.block_facts(source, cx));
            match facts {
                Some(facts) => block_frame(
                    &state,
                    facts,
                    content.into_any_element(),
                    controls.clone(),
                    layout,
                    selection_color,
                    window,
                    cx,
                ),
                None => {
                    let measured = state.read(cx).block_bounds.clone();
                    content
                        .on_prepainted(move |bounds, window, _| {
                            if let Some(index) = index {
                                measured
                                    .borrow_mut()
                                    .insert(index, window.element_to_window(bounds));
                            }
                        })
                        .into_any_element()
                }
            }
        });
        self.frame = Some(host.clone());
        let task_state = cx.entity().downgrade();
        let task_revision = self.projection.revision;
        let handler = BlockTaskHandler(Rc::new(move |node, value, window, cx| {
            if let Some(state) = task_state.upgrade() {
                state.update(cx, |state, cx| {
                    if state
                        .snapshot()
                        .is_ok_and(|snapshot| snapshot.revision() != task_revision)
                    {
                        state.record_error(
                            BlockEditorError::Command(
                                "Task action belongs to an older document revision".into(),
                            ),
                            cx,
                        );
                        return;
                    }
                    if let Err(error) = state.toggle_task(node, value, window, cx) {
                        state.record_error(error, cx);
                    }
                });
            }
        }));
        let handler = (!self.read_only && !self.disabled).then_some(handler);
        let native_handler = handler.clone();
        let document = if let Some(renderer) = config.renderer {
            renderer(&self.text_view, host, handler.clone(), window, cx)
        } else {
            let mut view = TextView::new(&self.text_view)
                .appearance((*config.appearance).clone())
                .document_host(host);
            if let Some(handler) = native_handler {
                view = view.on_task_toggle(move |node, value, window, cx| {
                    (handler.0)(node, value, window, cx)
                });
            }
            if let Some(height) = config.height {
                view = view.viewport_height(height);
            }
            view.into_any_element()
        };
        let value = self
            .active_leaf()
            .expect("Active leaf")
            .map
            .text()
            .to_owned();
        let input = super::input::NativeBlockInput::new(
            cx.entity(),
            value.into(),
            self.label.clone(),
            self.read_only || self.disabled,
            self.disabled,
        );
        use crate::popup::{
            PopupAlign, PopupAxisCollision, PopupExit, PopupFocusOptions, PopupFocusPolicy,
            PopupFocusTarget, PopupHandle, PopupModality, PopupPositionOptions, PopupSide,
            PopupVisibility,
        };
        let matched = self
            .current_slash()
            .expect("Valid slash projection")
            .filter(|_| self.focus.is_focused(window) && !cx.has_active_drag());
        let popup = PopupHandle::for_element(
            format!("block-slash-{:?}", cx.entity_id()).into(),
            window,
            cx,
        );
        let dismiss = cx.entity().downgrade();
        popup.synchronize_with_focus(
            if matched.is_some() {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            PopupExit::Immediate,
            PopupModality::NonModal,
            PopupFocusOptions {
                policy: PopupFocusPolicy::Editable,
                initial: PopupFocusTarget::None,
                final_target: PopupFocusTarget::None,
            },
            self.focus.clone(),
            Rc::new(move |_, _, cx| {
                if let Some(state) = dismiss.upgrade() {
                    state.update(cx, |state, cx| {
                        if let Err(error) = state.dismiss_slash(cx) {
                            state.record_error(error, cx);
                        }
                    });
                }
            }),
            None,
            window,
            cx,
        );
        let menu = matched.as_ref().map(|matched| {
            let owner = cx.entity().downgrade();
            let revision = matched.revision;
            let facts = SlashMenuFacts {
                id: format!("block-slash-command-{:?}", cx.entity_id()).into(),
                query: matched.query.clone(),
                commands: self.slash_commands.clone(),
                input: self.slash_input.clone(),
                activate: Rc::new(move |id, window, cx| {
                    if let Some(state) = owner.upgrade() {
                        state.update(cx, |state, cx| {
                            if let Err(error) = state.execute_slash(revision, id, window, cx) {
                                state.record_error(error, cx);
                            }
                            window.focus(&state.focus, cx);
                        });
                    }
                }),
            };
            let menu = match &config.controls.slash {
                Some(render) => render(&facts, window, cx),
                None => facts.present(
                    crate::Command::new(facts.id.clone(), facts.query.clone()),
                    |entry| {
                        crate::CommandItem::new(
                            entry.id.clone(),
                            entry.id.clone(),
                            entry.label.clone(),
                        )
                    },
                ),
            };
            let surface = popup.decorate_passive_popup(
                div()
                    .id("block-slash-surface")
                    .w(px(280.))
                    .occlude()
                    .child(menu),
            );
            popup.positioned(
                PopupPositionOptions {
                    min_anchor_width: None,
                    side: PopupSide::Bottom,
                    align: PopupAlign::Start,
                    side_offset: px(6.),
                    align_offset: px(0.),
                    collision_padding: gpui::Edges::all(px(8.)),
                    side_collision: PopupAxisCollision::Flip,
                    align_collision: PopupAxisCollision::Shift,
                },
                surface,
            )
        });
        if matched.is_none() {
            self.slash_input.disconnect();
        }
        let prepaint_owner = cx.entity().downgrade();
        let can_drop_owner = cx.entity().downgrade();
        let mut root = div()
            .id("block-editor")
            .accessibility_id(self.slash_input.owner_id())
            .relative()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .key_context(
                if self
                    .active_leaf()
                    .is_ok_and(|leaf| leaf.kind == super::projection::LeafKind::Cell)
                {
                    "KinuTextInput KinuBlockEditor KinuBlockCell"
                } else {
                    if self
                        .active_leaf()
                        .is_ok_and(|leaf| leaf.kind == super::projection::LeafKind::Code)
                    {
                        "KinuTextInput KinuBlockEditor KinuBlockCode"
                    } else {
                        if self.selection().is_ok_and(|selection| self.item_nodes.range(..=selection.head).next_back().is_some_and(|(_,item)| selection.head <= item.source.end)) {
                            "KinuTextInput KinuBlockEditor KinuBlockList"
                        } else {
                            "KinuTextInput KinuBlockEditor"
                        }
                    }
                },
            )
            .cursor(gpui::CursorStyle::IBeam)
            .on_action(cx.listener(|state, _: &ToggleBold, window, cx| {
                if let Err(error) = state.execute(
                    state.projection.revision,
                    super::DocumentCommand::ToggleMark(super::InlineMark::Bold),
                    window,
                    cx,
                ) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &ToggleItalic, window, cx| {
                if let Err(error) = state.execute(
                    state.projection.revision,
                    super::DocumentCommand::ToggleMark(super::InlineMark::Italic),
                    window,
                    cx,
                ) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &ToggleStrike, window, cx| {
                if let Err(error) = state.execute(
                    state.projection.revision,
                    super::DocumentCommand::ToggleMark(super::InlineMark::Strikethrough),
                    window,
                    cx,
                ) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &ToggleCode, window, cx| {
                if let Err(error) = state.execute(
                    state.projection.revision,
                    super::DocumentCommand::ToggleMark(super::InlineMark::Code),
                    window,
                    cx,
                ) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &IndentList, window, cx| {
                if let Err(error) = state.execute(state.projection.revision, super::DocumentCommand::IndentList, window, cx) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &OutdentList, window, cx| {
                if let Err(error) = state.execute(state.projection.revision, super::DocumentCommand::OutdentList, window, cx) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &IndentCode, window, cx| {
                if let Err(error) = state.execute(
                    state.projection.revision,
                    super::DocumentCommand::IndentCode,
                    window,
                    cx,
                ) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &OutdentCode, window, cx| {
                if let Err(error) = state.execute(
                    state.projection.revision,
                    super::DocumentCommand::OutdentCode,
                    window,
                    cx,
                ) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &ExtendBlocksUp, window, cx| {
                if let Err(error) = state.extend_blocks(-1, window, cx) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &ExtendBlocksDown, window, cx| {
                if let Err(error) = state.extend_blocks(1, window, cx) {
                    state.record_error(error, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &MoveBlockUp, window, cx| {
                if let Err(error) =
                    state.move_active_blocks(super::selection::BlockMovement::Previous, window, cx)
                {
                    state.record_error(error, cx);
                }
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &MoveBlockDown, window, cx| {
                if let Err(error) =
                    state.move_active_blocks(super::selection::BlockMovement::Next, window, cx)
                {
                    state.record_error(error, cx);
                }
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &NextCell, window, cx| {
                if let Err(error) = state.next_cell(false, window, cx) {
                    state.record_error(error, cx);
                }
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|state, _: &PreviousCell, window, cx| {
                if let Err(error) = state.next_cell(true, window, cx) {
                    state.record_error(error, cx);
                }
                cx.stop_propagation();
            }))
            .on_action(
                cx.listener(|state, action: &crate::input::InputCommand, window, cx| {
                    if let Err(error) = state.command(action.command, window, cx) {
                        state.record_error(error, cx);
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|state, event: &gpui::MouseDownEvent, window, cx| {
                    if state.disabled {
                        return;
                    }
                    if let Err(error) =
                        state.pointer(event.position, event.modifiers.shift, window, cx)
                    {
                        state.record_error(error, cx);
                    }
                    state.selecting = true;
                    window.prevent_default();
                    cx.stop_propagation();
                }),
            )
            .on_hover(cx.listener(|state, hovered, _, cx| {
                if !hovered {
                    let changed =
                        state.hovered_item.take().is_some() | state.hovered_block.take().is_some();
                    if changed {
                        cx.notify();
                    }
                }
            }))
            .on_mouse_move(
                cx.listener(|state, event: &gpui::MouseMoveEvent, window, cx| {
                    let hovered = state
                        .item_bounds
                        .borrow()
                        .iter()
                        .filter(|(_, (_, bounds))| bounds.contains(&event.position))
                        .min_by_key(|(_, (source, _))| source.len())
                        .map(|(start, _)| *start);
                    let hovered_block = state
                        .block_bounds
                        .borrow()
                        .iter()
                        .find(|(_, bounds)| bounds.contains(&event.position))
                        .map(|(index, _)| *index);
                    if state.hovered_block != hovered_block {
                        state.hovered_block = hovered_block;
                        cx.notify();
                    }
                    if state.hovered_item != hovered {
                        state.hovered_item = hovered;
                        cx.notify();
                    }
                    if state.selecting && event.pressed_button == Some(gpui::MouseButton::Left) {
                        if let Err(error) = state.pointer(event.position, true, window, cx) {
                            state.record_error(error, cx);
                        }
                    }
                }),
            )
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|state, _, _, _| state.selecting = false),
            )
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|state, _, _, _| state.selecting = false),
            )
            .on_drag_move(
                cx.listener(|state, event: &gpui::DragMoveEvent<BlockDrag>, _, cx| {
                    let drag = event.drag(cx);
                    if drag.owner == cx.entity_id()
                        && drag.revision == state.projection.revision
                        && !state.read_only
                        && !state.disabled
                    {
                        state.update_drop_target(event.event.position, cx);
                        cx.notify();
                    }
                }),
            )
            .on_drop(cx.listener(|state, drag: &BlockDrag, window, cx| {
                if drag.owner != cx.entity_id() {
                    return;
                }
                state.update_drop_target(window.mouse_position(), cx);
                if let Some(source) = &drag.facts.list_item {
                    let moved_source = state.list_drag_source(source);
                    if let Some((target, edge)) = state.list_drop_target.take() {
                        if let Err(error) = moved_source.and_then(|source| {
                            state.execute(
                                drag.revision,
                                super::DocumentCommand::MoveListItem {
                                    source,
                                    target,
                                    edge,
                                },
                                window,
                                cx,
                            )
                        }) {
                            state.record_error(error, cx);
                        }
                    }
                    state.list_drag = None;
                    state.drag_position = None;
                    window.focus(&state.focus, cx);
                    cx.notify();
                    return;
                }
                if let Some(before) = state.drop_target.take() {
                    let result = if state
                        .document_selection
                        .blocks()
                        .is_some_and(|range| range.contains(&drag.index))
                    {
                        state.execute(
                            drag.revision,
                            super::DocumentCommand::MoveBlocks { before },
                            window,
                            cx,
                        )
                    } else {
                        state.move_block(drag.revision, drag.index, before, window, cx)
                    };
                    if let Err(error) = result {
                        state.record_error(error, cx);
                    } else {
                        window.focus(&state.focus, cx);
                    }
                }
                state.drag_position = None;
                cx.notify();
            }))
            .can_drop(move |payload, _, cx| {
                payload.downcast_ref::<BlockDrag>().is_some_and(|drag| {
                    can_drop_owner.upgrade().is_some_and(|owner| {
                        let state = owner.read(cx);
                        drag.owner == owner.entity_id()
                            && drag.revision == state.projection.revision
                            && !state.read_only
                            && !state.disabled
                    })
                })
            })
            .on_prepainted(move |bounds, window, cx| {
                popup.measure_trigger(bounds, window);
                if let Some(owner) = prepaint_owner.upgrade() {
                    owner.update(cx, |state, cx| {
                        state.drag_viewport = Some(window.element_to_window(bounds));
                        if let Some(start) = state.pending_item_focus.take()
                            && let Some(focus) = state.item_focus.get(&start).cloned()
                        {
                            window.defer(cx, move |window, cx| window.focus(&focus, cx));
                        }
                        if let Some(index) = state.pending_handle_focus.take()
                            && let Some(focus) = state.handle_focus.get(&index).cloned()
                        {
                            window.defer(cx, move |window, cx| window.focus(&focus, cx));
                        }
                        if let (Some(frame), Ok(leaf), Ok(selection)) =
                            (&state.frame, state.active_leaf(), state.selection())
                        {
                            let index = leaf
                                .map
                                .display_position(
                                    super::SourceByte(selection.head),
                                    super::BoundaryBias::Before,
                                )
                                .map(|position| position.0);
                            if let Ok(index) = index
                                && let Some(bounds) = frame.caret_bounds(
                                    crate::document_host::DocumentHit {
                                        leaf: leaf.id,
                                        caret: RichTextCaret {
                                            index,
                                            affinity: state.affinity,
                                        },
                                    },
                                    px(1.),
                                )
                            {
                                popup.set_window_anchor(bounds);
                                if state.reveal_requested {
                                    let list = state.text_view.read(cx).scroll_handle().clone();
                                    let viewport = window.element_to_window(list.viewport_bounds());
                                    state.reveal_requested = false;
                                    if !viewport.is_empty() {
                                        let delta = -crate::scroll_area::reveal_delta(
                                            bounds.top(),
                                            bounds.bottom(),
                                            viewport.top(),
                                            viewport.bottom(),
                                        );
                                        if delta != px(0.) {
                                            list.scroll_by(delta);
                                            window.refresh();
                                            cx.notify();
                                        }
                                    }
                                }
                            }
                        }
                    });
                }
            })
            .child(document)
            .child(input)
            .children(menu);
        root.style().refine(&config.style);
        root.into_any_element()
    }
}

fn block_selection(content: gpui::AnyElement, color: Option<Hsla>) -> gpui::AnyElement {
    match color {
        None => content,
        Some(color) => div()
            .relative()
            .w_full()
            .min_w_0()
            .child(content)
            .child(div().absolute().top_0().left_0().size_full().bg(color))
            .into_any_element(),
    }
}

fn block_body(
    content: gpui::AnyElement,
    gutter: Pixels,
    placeholder: Option<(gpui::SharedString, Hsla)>,
) -> gpui::Div {
    let mut body = div().relative().flex_1().min_w_0().child(content);
    if let Some((text, color)) = placeholder {
        body = body.child(
            div()
                .id("block-placeholder")
                .absolute()
                .left_0()
                .top_0()
                .role(gpui::Role::Label)
                .aria_label(text.clone())
                .text_color(color)
                .pointer_events(false)
                .child(text),
        );
    }
    div()
        .relative()
        .flex()
        .w_full()
        .min_w_0()
        .child(div().w(gutter).flex_none())
        .child(body)
}

fn block_frame(
    state: &Entity<BlockEditorState>,
    facts: BlockHandleFacts,
    content: gpui::AnyElement,
    controls: Rc<Controls>,
    layout: crate::document_host::DocumentBlockLayout,
    selection_color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let item_source = facts.list_item.clone();
    let revision = state.read(cx).projection.revision;
    let target = state.read(cx).drop_target;
    let drag = BlockDrag {
        owner: state.entity_id(),
        revision,
        index: facts.index,
        facts: facts.clone(),
    };
    let preview = controls.preview.clone();
    let drag_focus = state.read(cx).focus.clone();
    let drag_owner = state.downgrade();
    let up = state.downgrade();
    let down = state.downgrade();
    let index = facts.index;
    let selected = match (&facts.list_position, &state.read(cx).document_selection) {
        (
            Some((item_parent, index)),
            super::DocumentSelection::ListItems {
                parent,
                anchor,
                head,
            },
        ) => (item_parent == parent && anchor.min(head) <= index && index <= anchor.max(head)) || state.read(cx).item_nodes.values().any(|ancestor| ancestor.parent.source_range.as_ref()==Some(parent) && anchor.min(head)<=&ancestor.index && &ancestor.index<=anchor.max(head) && item_source.as_ref().is_some_and(|source|ancestor.source.start<=source.start && source.end<=ancestor.source.end)),
        (None, selection) => selection
            .blocks()
            .is_some_and(|range| range.contains(&facts.index)),
        _ => false,
    };
    let content = block_selection(
        content,
        (item_source.is_some() && selected).then_some(selection_color),
    );
    if window.element_context::<crate::document_host::ListItemFragment>().is_some_and(|fragment|fragment.continuation) {return content;}
    let click_owner = state.downgrade();
    let click_focus = facts.focus.clone();
    let item_visible = item_source
        .as_ref()
        .is_some_and(|source| state.read(cx).hovered_item == Some(source.start));
    let block_visible = item_source.is_none()
        && state.read(cx).hovered_item.is_none()
        && state.read(cx).hovered_block == Some(index);
    let handle_focused = facts.focus.is_focused(window) && window.last_input_was_keyboard();
    let mut facts = facts;
    facts.visible = item_visible || block_visible || handle_focused;
    let handle = match &controls.handle {
        Some(render) => render(&facts, window, cx),
        None => crate::Button::new(facts.id.clone())
            .track_focus(&facts.focus)
            .accessibility_label(format!("Move {}", facts.label))
            .cursor(gpui::CursorStyle::OpenHand)
            .child("↕")
            .into_any_element(),
    };
    let click_item = item_source.clone();
    let drag_item = item_source.clone();
    let up_item = item_source.clone();
    let down_item = item_source.clone();
    let handle = div()
        .id((facts.id.clone(), "drag"))
        .pointer_events(facts.visible)
        .when(controls.handle_presentation == HandlePresentation::Immediate && !facts.visible, |handle| handle.invisible())
        .key_context("KinuBlockHandle")
        .cursor(gpui::CursorStyle::OpenHand)
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event, window, cx| {
            if let Some(owner) = click_owner.upgrade() {
                owner.update(cx, |state, cx| {
                    if let Some(source) = &click_item {
                        let anchor = match &state.document_selection {
                            super::DocumentSelection::ListItems { anchor, .. }
                                if event.modifiers().shift =>
                            {
                                state
                                    .projection
                                    .list_selection(&state.document_selection)
                                    .and_then(|(parent, _)| {
                                        parent.children[*anchor].source_range.clone().ok_or_else(
                                            || {
                                                BlockEditorError::Command(
                                                    "List selection anchor has no source range"
                                                        .into(),
                                                )
                                            },
                                        )
                                    })
                            }
                            _ => Ok(source.clone()),
                        };
                        let anchor = match anchor {
                            Ok(anchor) => anchor,
                            Err(error) => {
                                state.record_error(error, cx);
                                return;
                            }
                        };
                        if let Err(error) =
                            state.select_list_items(revision, anchor, source.clone(), window, cx)
                        {
                            state.record_error(error, cx);
                            return;
                        }
                        window.focus(&click_focus, cx);
                        cx.notify();
                        return;
                    }
                    let anchor = if event.modifiers().shift {
                        match state.document_selection {
                            super::DocumentSelection::Blocks { anchor, .. } => anchor,
                            _ => index,
                        }
                    } else {
                        index
                    };
                    if let Err(error) = state.select_blocks(revision, anchor, index, window, cx) {
                        state.record_error(error, cx);
                    }
                    window.focus(&click_focus, cx);
                });
            }
            cx.stop_propagation();
        })
        .on_drag(drag, move |drag: &BlockDrag, _, window, cx| {
            window.focus(&drag_focus, cx);
            if let Some(owner) = drag_owner.upgrade() {
                owner.update(cx, |state, cx| {
                    if let Some(source) = &drag_item {
                        let result = state.list_drag_source(source).and_then(|moved| {
                            if matches!(
                                state.document_selection,
                                super::DocumentSelection::ListItems { .. }
                            ) && state
                                .projection
                                .list_selection_source(&state.document_selection)?
                                == moved
                            {
                                return Ok(());
                            }
                            state.select_list_items(
                                drag.revision,
                                source.clone(),
                                source.clone(),
                                window,
                                cx,
                            )
                        });
                        if let Err(error) = result {
                            state.record_error(error, cx);
                        }
                    }
                    state.list_drag = drag_item.clone();
                    state.update_drop_target(window.mouse_position(), cx)
                });
            }
            cx.new(|_| BlockDragPreview {
                facts: drag.facts.clone(),
                render: preview.clone(),
            })
        })
        .on_action(move |_: &MoveBlockUp, window, cx| {
            if let Some(state) = up.upgrade() {
                state.update(cx, |state, cx| {
                    if let Err(error) = match &up_item {
                        Some(source) => state.move_item_adjacent(
                            source,
                            super::selection::BlockMovement::Previous,
                            revision,
                            window,
                            cx,
                        ),
                        None => state.move_handle_up(index, revision, window, cx),
                    } {
                        state.record_error(error, cx);
                    }
                });
            }
            cx.stop_propagation();
        })
        .on_action(move |_: &MoveBlockDown, window, cx| {
            if let Some(state) = down.upgrade() {
                state.update(cx, |state, cx| {
                    if let Err(error) = match &down_item {
                        Some(source) => state.move_item_adjacent(
                            source,
                            super::selection::BlockMovement::Next,
                            revision,
                            window,
                            cx,
                        ),
                        None => state.move_handle_down(index, revision, window, cx),
                    } {
                        state.record_error(error, cx);
                    }
                });
            }
            cx.stop_propagation();
        })
        .flex()
        .items_center()
        .when_some(layout.first_line_height, |handle, height| handle.h(height))
        .child(handle)
        .absolute()
        .left(
            item_source
                .as_ref()
                .map_or(px(0.), |_| -controls.gutter.unwrap_or(px(28.))),
        )
        .top_0();
    let handle = gpui::deferred(handle);
    let item_measured = state.read(cx).item_bounds.clone();
    let measure_item = item_source.clone();
    let measure_gutter = controls.gutter.unwrap_or(px(28.));
    let measured = state.read(cx).block_bounds.clone();
    let indicator = controls.indicator.unwrap_or(window.text_style().color);
    let gutter = controls.gutter.unwrap_or(px(28.));
    let mut row = div()
        .id((facts.id, "row"))
        .relative()
        .w_full()
        .min_w_0()
        .child(content)
        .child(handle)
        .on_prepainted(move |bounds, window, _| {
            if let Some(source) = &measure_item {
                let mut bounds = window.element_to_window(bounds);
                bounds.origin.x -= measure_gutter;
                bounds.size.width += measure_gutter;
                item_measured
                    .borrow_mut()
                    .insert(source.start, (source.clone(), bounds));
            } else {
                measured
                    .borrow_mut()
                    .insert(index, window.element_to_window(bounds));
            }
        });
    if item_source.is_none()
        && (target == Some(index)
            || (target == Some(index + 1)
                && index + 1 == state.read(cx).projection.movable_blocks().len()))
    {
        row = row.child(
            div()
                .absolute()
                .left(gutter)
                .right_0()
                .h(px(2.))
                .bg(indicator)
                .when(target == Some(index), |line| line.top_0())
                .when(target != Some(index), |line| line.bottom_0()),
        );
    }
    if let Some(source) = item_source {
        if let Some((target, edge)) = &state.read(cx).list_drop_target {
            if *target == source {
                row = row.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(px(2.))
                        .bg(indicator)
                        .when(*edge == super::ListItemEdge::Before, |line| line.top_0())
                        .when(*edge == super::ListItemEdge::After, |line| line.bottom_0()),
                );
            }
        }
    }
    row.into_any_element()
}
