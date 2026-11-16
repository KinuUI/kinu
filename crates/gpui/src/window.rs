#[cfg(feature = "profiler")]
use crate::DebugFrameOverlayMode;
#[cfg(any(feature = "inspector", debug_assertions))]
use crate::Inspector;
#[cfg(feature = "profiler")]
use crate::profiler;
use crate::{
    Action, AnyDrag, AnyElement, AnyImageCache, AnyTooltip, AnyView, App, AppContext, Arena, Asset,
    AsyncWindowContext, AtlasTile, AvailableSpace, BackdropBlur, Background, BorderStyle, Bounds,
    BoxShadow, Capslock, Context, Corners, CursorHideMode, CursorStyle, Decorations, DevicePixels,
    DispatchActionListener, DispatchNodeId, DispatchTree, DisplayId, Edges, Effect, Entity,
    EntityId, EventEmitter, FileDropEvent, FontId, Global, GlobalElementId, GlyphId, GpuSpecs,
    Hsla, InputHandler, InputPreference, IsZero, KeyBinding, KeyContext, KeyDownEvent, KeyEvent,
    Keystroke, KeystrokeEvent, LayoutId, LineLayoutIndex, Modifiers, ModifiersChangedEvent,
    MonochromeSprite, MouseButton, MouseEvent, MouseMoveEvent, MouseUpEvent, Path, Pixels,
    PlatformAtlas, PlatformDisplay, PlatformInput, PlatformInputHandler, PlatformWindow, Point,
    PolychromeSprite, Priority, PromptButton, PromptLevel, Quad, Render, RenderGlyphParams,
    RenderImage, RenderImageParams, RenderSvgParams, Replay, ResizeEdge, SMOOTH_SVG_SCALE_FACTOR,
    SUBPIXEL_VARIANTS_X, SUBPIXEL_VARIANTS_Y, ScaledPixels, Scene, Shadow, SharedString, Size,
    StrikethroughStyle, Style, SubpixelSprite, SubscriberSet, Subscription, SystemWindowTab,
    SystemWindowTabController, TabStopMap, TaffyLayoutEngine, Task, TextInputConfiguration,
    TextInputStateChange, TextRenderingMode, TextStyle, TextStyleRefinement, ThermalState,
    TransformationMatrix, Underline, UnderlineStyle, WindowAppearance, WindowBackgroundAppearance,
    WindowBounds, WindowControls, WindowDecorations, WindowInsets, WindowOptions, WindowParams,
    WindowTextSystem, WindowVisibility, point, prelude::*, px, rems, size, transparent_black,
};

use crate::gestures::{GestureTuning, RecognizedTouchGesture, TouchGestureRecognizer};
use crate::interactive::TouchEvent;
use anyhow::{Context as _, Result, anyhow};
use collections::{FxHashMap, FxHashSet};
use derive_more::{Deref, DerefMut};
use futures::channel::oneshot;
use gpui_util::post_inc;
use gpui_util::{ResultExt, measure};
use itertools::FoldWhile::{Continue, Done};
use itertools::Itertools;
#[cfg(any(target_os = "macos", target_os = "ios"))]
use objc2_core_foundation::CFRetained;
#[cfg(any(target_os = "macos", target_os = "ios"))]
use objc2_core_video::CVPixelBuffer;
use parking_lot::{RwLock, RwLockUpgradableReadGuard};
use raw_window_handle::{HandleError, HasDisplayHandle, HasWindowHandle};
use refineable::Refineable;
use scheduler::Instant;
use slotmap::SlotMap;
use smallvec::SmallVec;
use std::{
    any::{Any, TypeId},
    borrow::Cow,
    cell::{Cell, RefCell},
    cmp,
    fmt::{Debug, Display},
    hash::{Hash, Hasher},
    marker::PhantomData,
    mem,
    ops::{DerefMut, Range},
    rc::Rc,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
    thread::AccessError,
    time::Duration,
};
use uuid::Uuid;

pub(crate) mod a11y;
mod prompts;

pub use a11y::A11ySubtreeBuilder;

#[cfg(not(target_family = "wasm"))]
use self::a11y::ROOT_NODE_ID;
use self::a11y::{A11y, A11yParentPath};
use crate::util::{
    atomic_incr_if_not_zero, ceil_to_device_pixel, floor_to_device_pixel, round_half_toward_zero,
    round_half_toward_zero_f64, round_stroke_to_device_pixel, round_to_device_pixel,
};
pub use prompts::*;

/// Default window size used when no explicit size is provided.
pub const DEFAULT_WINDOW_SIZE: Size<Pixels> = size(px(1536.), px(1095.));

/// A 6:5 aspect ratio minimum window size to be used for functional,
/// additional-to-main-Zed windows, like the settings and rules library windows.
pub const DEFAULT_ADDITIONAL_WINDOW_SIZE: Size<Pixels> = Size {
    width: Pixels(900.),
    height: Pixels(750.),
};

/// Represents the two different phases when dispatching events.
#[derive(Default, Copy, Clone, Debug, Eq, PartialEq)]
pub enum DispatchPhase {
    /// After the capture phase comes the bubble phase, in which mouse event listeners are
    /// invoked front to back and keyboard event listeners are invoked from the focused element
    /// to the root of the element tree. This is the phase you'll most commonly want to use when
    /// registering event listeners.
    #[default]
    Bubble,
    /// During the initial capture phase, mouse event listeners are invoked back to front, and keyboard
    /// listeners are invoked from the root of the tree downward toward the focused element. This phase
    /// is used for special purposes such as clearing the "pressed" state for click events. If
    /// you stop event propagation during this phase, you need to know what you're doing. Handlers
    /// outside of the immediate region may rely on detecting non-local events during this phase.
    Capture,
}

impl DispatchPhase {
    /// Returns true if this represents the "bubble" phase.
    #[inline]
    pub fn bubble(self) -> bool {
        self == DispatchPhase::Bubble
    }

    /// Returns true if this represents the "capture" phase.
    #[inline]
    pub fn capture(self) -> bool {
        self == DispatchPhase::Capture
    }
}

struct WindowInvalidatorInner {
    #[cfg(feature = "profiler")]
    pub window_id: WindowId,
    pub dirty: bool,
    pub draw_phase: DrawPhase,
    pub dirty_views: FxHashSet<EntityId>,
    pub update_count: usize,
    #[cfg(feature = "profiler")]
    pub frame_dirty: FrameDirtyAccumulator,
    pub platform_waker: Option<Rc<dyn Fn()>>,
}

/// Per-frame invalidation bookkeeping, drained at draw time and emitted to the
/// frame profiler. Tracks when the current frame first became dirty and how
/// many invalidations were coalesced into it, whenever the profiler is
/// compiled in. Retention of the resulting per-frame records is what
/// `profiler::trace_enabled()` controls, not this measurement.
#[cfg(feature = "profiler")]
#[derive(Default)]
struct FrameDirtyAccumulator {
    dirty_at: Option<Instant>,
    invalidations: u64,
}

/// Why GPUI capped a window's frame rate.
#[derive(Clone, Copy)]
enum FrameRateLimit {
    /// The window isn't focused.
    Inactive,
    /// The system is under thermal pressure.
    Thermal,
}

#[derive(Clone)]
pub(crate) struct WindowInvalidator {
    inner: Rc<RefCell<WindowInvalidatorInner>>,
}

impl WindowInvalidator {
    pub fn new(#[allow(unused_variables)] window_id: WindowId) -> Self {
        WindowInvalidator {
            inner: Rc::new(RefCell::new(WindowInvalidatorInner {
                #[cfg(feature = "profiler")]
                window_id,
                dirty: true,
                draw_phase: DrawPhase::None,
                dirty_views: FxHashSet::default(),
                update_count: 0,
                #[cfg(feature = "profiler")]
                frame_dirty: FrameDirtyAccumulator::default(),
                platform_waker: None,
            })),
        }
    }

    pub fn invalidate_view(&self, entity: EntityId, cx: &mut App) -> bool {
        let mut inner = self.inner.borrow_mut();
        inner.update_count += 1;
        inner.dirty_views.insert(entity);
        if matches!(inner.draw_phase, DrawPhase::None | DrawPhase::Focus) {
            #[cfg(feature = "profiler")]
            let dirty_at = Self::record_frame_dirty(&mut inner);
            let became_dirty = !inner.dirty;
            inner.dirty = true;
            let waker = became_dirty.then(|| inner.platform_waker.clone()).flatten();
            #[cfg(feature = "profiler")]
            let window_id = inner.window_id;
            drop(inner);
            #[cfg(feature = "profiler")]
            if became_dirty {
                profiler::journal::record_frame_pending(window_id, dirty_at);
            }
            cx.push_effect(Effect::Notify { emitter: entity });
            if let Some(waker) = waker {
                waker();
            }
            true
        } else {
            false
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.inner.borrow().dirty
    }

    pub fn set_dirty(&self, dirty: bool) {
        let mut inner = self.inner.borrow_mut();
        let became_dirty = dirty && !inner.dirty;
        inner.dirty = dirty;
        if dirty {
            inner.update_count += 1;
        }
        #[cfg(feature = "profiler")]
        let dirty_at = dirty.then(|| Self::record_frame_dirty(&mut inner));
        let waker = became_dirty.then(|| inner.platform_waker.clone()).flatten();
        #[cfg(feature = "profiler")]
        let window_id = inner.window_id;
        drop(inner);
        #[cfg(feature = "profiler")]
        if became_dirty && let Some(dirty_at) = dirty_at {
            profiler::journal::record_frame_pending(window_id, dirty_at);
        }
        if let Some(waker) = waker {
            waker();
        }
    }

    pub fn set_platform_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        let mut inner = self.inner.borrow_mut();
        inner.platform_waker = waker;
        let waker = inner.dirty.then(|| inner.platform_waker.clone()).flatten();
        drop(inner);
        if let Some(waker) = waker {
            waker();
        }
    }

    /// Wakes the platform's frame-request source so a frame request is
    /// delivered even if the platform stops requesting frames for idle
    /// windows. No-op on platforms without a frame waker.
    pub fn wake_platform(&self) {
        let waker = self.inner.borrow().platform_waker.clone();
        if let Some(waker) = waker {
            waker();
        }
    }

    pub fn set_phase(&self, phase: DrawPhase) {
        self.inner.borrow_mut().draw_phase = phase
    }

    pub fn update_count(&self) -> usize {
        self.inner.borrow().update_count
    }

    #[cfg(feature = "profiler")]
    fn record_frame_dirty(inner: &mut WindowInvalidatorInner) -> Instant {
        let dirty_at = *inner.frame_dirty.dirty_at.get_or_insert_with(Instant::now);
        inner.frame_dirty.invalidations += 1;
        dirty_at
    }

    #[cfg(feature = "profiler")]
    fn take_frame_dirty(&self) -> FrameDirtyAccumulator {
        mem::take(&mut self.inner.borrow_mut().frame_dirty)
    }

    pub fn take_views(&self) -> FxHashSet<EntityId> {
        mem::take(&mut self.inner.borrow_mut().dirty_views)
    }

    pub fn replace_views(&self, views: FxHashSet<EntityId>) {
        self.inner.borrow_mut().dirty_views = views;
    }

    pub fn not_drawing(&self) -> bool {
        self.inner.borrow().draw_phase == DrawPhase::None
    }

    #[track_caller]
    pub fn debug_assert_paint(&self) {
        debug_assert!(
            matches!(self.inner.borrow().draw_phase, DrawPhase::Paint),
            "this method can only be called during paint"
        );
    }

    #[track_caller]
    pub fn debug_assert_prepaint(&self) {
        debug_assert!(
            matches!(self.inner.borrow().draw_phase, DrawPhase::Prepaint),
            "this method can only be called during request_layout, or prepaint"
        );
    }

    #[track_caller]
    pub fn debug_assert_paint_or_prepaint(&self) {
        debug_assert!(
            matches!(
                self.inner.borrow().draw_phase,
                DrawPhase::Paint | DrawPhase::Prepaint
            ),
            "this method can only be called during request_layout, prepaint, or paint"
        );
    }
}

type AnyObserver = Box<dyn FnMut(&mut Window, &mut App) -> bool + 'static>;

pub(crate) type AnyWindowFocusListener =
    Box<dyn FnMut(&WindowFocusEvent, &mut Window, &mut App) -> bool + 'static>;

pub(crate) struct WindowFocusEvent {
    pub(crate) previous_focus_path: SmallVec<[FocusId; 8]>,
    pub(crate) current_focus_path: SmallVec<[FocusId; 8]>,
}

impl WindowFocusEvent {
    pub fn is_focus_in(&self, focus_id: FocusId) -> bool {
        !self.previous_focus_path.contains(&focus_id) && self.current_focus_path.contains(&focus_id)
    }

    pub fn is_focus_out(&self, focus_id: FocusId) -> bool {
        self.previous_focus_path.contains(&focus_id) && !self.current_focus_path.contains(&focus_id)
    }
}

/// This is provided when subscribing for `Context::on_focus_out` events.
pub struct FocusOutEvent {
    /// A weak focus handle representing what was blurred.
    pub blurred: WeakFocusHandle,
}

slotmap::new_key_type! {
    /// A globally unique identifier for a focusable element.
    pub struct FocusId;
}

thread_local! {
    /// Fallback arena used when no app-specific arena is active.
    /// In production, each window draw sets CURRENT_ELEMENT_ARENA to the app's arena.
    pub(crate) static ELEMENT_ARENA: RefCell<Arena> = RefCell::new(Arena::new(1024 * 1024));

    /// Points to the current App's element arena during draw operations.
    /// This allows multiple test Apps to have isolated arenas, preventing
    /// cross-session corruption when the scheduler interleaves their tasks.
    static CURRENT_ELEMENT_ARENA: Cell<Option<*const RefCell<Arena>>> = const { Cell::new(None) };
}

/// Whether a window draw is currently in progress on this thread.
///
/// This holds exactly while an `ElementArenaScope` is active: nested scopes
/// restore the previous (still set) arena pointer, so `CURRENT_ELEMENT_ARENA`
/// is `Some` from the outermost draw's start to its end.
///
/// The `on_request_frame` callback uses this to defer draw requests that
/// arrive re-entrantly while a draw is already on the stack (e.g. via nested
/// message pumping in the Windows window procedure), instead of running a
/// nested draw or panicking on the already-borrowed App.
fn draw_in_progress() -> bool {
    CURRENT_ELEMENT_ARENA.with(|current| current.get().is_some())
}

/// Allocates an element in the current arena. Uses the app-specific arena if one
/// is active (during draw), otherwise falls back to the thread-local ELEMENT_ARENA.
#[inline(always)]
pub(crate) fn with_element_arena<R>(callback: impl FnOnce(&mut Arena) -> R) -> R {
    let mut callback = Some(callback);
    let mut result = None;
    let access = with_element_arena_erased(&mut |arena| {
        result = Some(callback.take().expect("arena callback runs once")(arena));
    });
    drop(callback);
    access.expect("cannot access a Thread Local Storage value during or after destruction");
    result.expect("arena callback produces a result")
}

/// Scope guard that sets CURRENT_ELEMENT_ARENA for the duration of a draw
/// operation and tracks the arena's scope depth, so that a nested draw's
/// `ArenaClearNeeded::clear` is deferred rather than freeing memory the outer
/// draw still references (see `Arena::clear`).
///
/// Call [`ElementArenaScope::exit`] with the same arena that was entered to
/// obtain the [`ArenaClearNeeded`] token the draw now owes; requiring `exit`
/// makes it impossible to request a clear before the scope has ended. The
/// scope's teardown — restoring the thread-local and balancing `begin_scope`
/// with `end_scope` — happens in `Drop`, so the arena's scope depth stays
/// balanced on every path, including when a panic unwinds a draw before `exit`
/// is reached. (If teardown lived only in `exit`, such a panic would leave the
/// scope depth permanently elevated and defer every future clear, leaking
/// memory unboundedly.)
pub(crate) struct ElementArenaScope {
    /// The entered arena: compared against the argument in `exit`, and
    /// dereferenced in `Drop` to end its scope (see the SAFETY note there).
    entered: *const RefCell<Arena>,
    previous: Option<*const RefCell<Arena>>,
    exited: bool,
}

impl ElementArenaScope {
    /// Enter a scope where element allocations use the given arena.
    pub(crate) fn enter(arena: &RefCell<Arena>) -> Self {
        arena.borrow_mut().begin_scope();
        let previous = CURRENT_ELEMENT_ARENA.with(|current| {
            let prev = current.get();
            current.set(Some(arena as *const RefCell<Arena>));
            prev
        });
        Self {
            entered: arena as *const RefCell<Arena>,
            previous,
            exited: false,
        }
    }

    /// End the scope: restores the previously-current arena and ends the
    /// arena's clear-deferral scope. Returns the token for the arena clear the
    /// draw now owes; producing it here makes it impossible to request a clear
    /// before the scope has ended (which would be silently deferred forever).
    ///
    /// Panics if passed a different arena than was entered: ending the scope
    /// of the wrong arena would unbalance two arenas' scope depths, allowing
    /// one of them to clear while a draw still references its memory.
    pub(crate) fn exit(mut self, arena: &RefCell<Arena>) -> ArenaClearNeeded {
        assert!(
            std::ptr::eq(self.entered, arena),
            "ElementArenaScope::exit called with a different arena than was entered"
        );
        self.exited = true;
        // Teardown (restoring the thread-local and ending the arena's
        // clear-deferral scope) runs in `Drop`, which fires both here — `self`
        // is dropped as `exit` returns, before the token reaches the caller —
        // and when a panic unwinds the draw before `exit` is reached.
        ArenaClearNeeded::new(arena)
    }
}

impl Drop for ElementArenaScope {
    fn drop(&mut self) {
        // Teardown lives here (rather than in `exit`) so it runs exactly once on
        // every path: `exit` consumes and drops the guard on the normal path,
        // and unwinding drops it on the panic path. Balancing `begin_scope` here
        // keeps the arena's scope depth correct even when a draw panics; if this
        // only happened in `exit`, a panic between `enter` and `exit` would leave
        // the depth elevated and defer every future clear.
        CURRENT_ELEMENT_ARENA.with(|current| {
            current.set(self.previous);
        });
        // SAFETY: `entered` came from a `&RefCell<Arena>` in `enter`, and the
        // arena (owned by the `App` being drawn) outlives this guard on both the
        // normal and unwinding paths, since the guard is a local of the draw.
        unsafe { &*self.entered }.borrow_mut().end_scope();
        if !self.exited && !std::thread::panicking() {
            debug_assert!(false, "ElementArenaScope dropped without calling exit()");
            log::error!(
                "ElementArenaScope dropped without calling exit(); \
                 the arena clear for this draw was never requested"
            );
        }
    }
}

/// Returned when the element arena has been used and so must be cleared before the next draw.
#[must_use]
pub struct ArenaClearNeeded {
    /// Identity of the arena that was drawn into. Only ever compared against
    /// another pointer in `clear`; never dereferenced.
    arena: *const RefCell<Arena>,
}

impl ArenaClearNeeded {
    /// Create a new ArenaClearNeeded token for the App whose arena was drawn
    /// into. Private: the only way to obtain one is [`ElementArenaScope::exit`].
    fn new(arena: &RefCell<Arena>) -> Self {
        Self {
            arena: arena as *const RefCell<Arena>,
        }
    }

    /// Clear the element arena of the App the draw ran against. If an enclosing
    /// draw is still in progress (this draw was nested inside it), the clear is
    /// deferred to the enclosing draw's own `ArenaClearNeeded` so that its live
    /// allocations aren't freed.
    ///
    /// Panics if passed a different App than the draw ran against, since
    /// clearing another App's arena could free memory its draws still
    /// reference.
    pub fn clear(self, cx: &mut App) {
        assert!(
            std::ptr::eq(self.arena, &cx.element_arena),
            "ArenaClearNeeded::clear called with a different App than the draw ran against"
        );
        cx.element_arena.borrow_mut().clear();
    }
}

#[derive(Default)]
pub(crate) struct FocusMap {
    pub(crate) handles: SlotMap<FocusId, FocusRef>,
    pub(crate) dropped_handles: Vec<FocusId>,
}

pub(crate) struct FocusRef {
    pub(crate) ref_count: AtomicUsize,
    pub(crate) tab_index: isize,
    pub(crate) tab_stop: bool,
}

impl FocusId {
    /// Obtains whether the element associated with this handle is currently focused.
    pub fn is_focused(&self, window: &Window) -> bool {
        window.focus == Some(*self)
    }

    /// Obtains whether the element associated with this handle contains the focused
    /// element or is itself focused.
    pub fn contains_focused(&self, window: &Window, cx: &App) -> bool {
        window
            .focused(cx)
            .is_some_and(|focused| self.contains(focused.id, window))
    }

    /// Obtains whether the element associated with this handle is contained within the
    /// focused element or is itself focused.
    pub fn within_focused(&self, window: &Window, cx: &App) -> bool {
        let focused = window.focused(cx);
        focused.is_some_and(|focused| focused.id.contains(*self, window))
    }

    /// Obtains whether this handle contains the given handle in the most recently rendered frame.
    pub(crate) fn contains(&self, other: Self, window: &Window) -> bool {
        window
            .rendered_frame
            .dispatch_tree
            .focus_contains(*self, other)
    }
}

/// An element context that reveals a chosen focus target when it is prepainted.
/// Container implementations supply the reveal operation; this context preserves
/// the target across cached views and deferred draw passes.
#[derive(Clone)]
pub struct FocusScroll {
    owner: EntityId,
    target: Option<FocusHandle>,
    reveal: Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>,
}
impl PartialEq for FocusScroll {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner && self.target == other.target
    }
}
impl FocusScroll {
    /// Creates a context for one container and one focus transition. None disables
    /// automatic requests while retaining an explicit reveal operation for children.
    pub fn new(
        owner: EntityId,
        target: Option<FocusHandle>,
        reveal: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            owner,
            target,
            reveal: Rc::new(reveal),
        }
    }
    pub(crate) fn matches(&self, focus: &FocusHandle) -> bool {
        self.target.as_ref() == Some(focus)
    }
    /// Reveals bounds through this container, optionally propagating them to ancestors.
    pub fn reveal(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        (self.reveal)(bounds, window, cx)
    }
}

/// A handle which can be used to track and manipulate the focused element in a window.
pub struct FocusHandle {
    pub(crate) id: FocusId,
    handles: Arc<RwLock<FocusMap>>,
    /// The index of this element in the tab order.
    pub tab_index: isize,
    /// Whether this element can be focused by tab navigation.
    pub tab_stop: bool,
}

impl std::fmt::Debug for FocusHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("FocusHandle({:?})", self.id))
    }
}

impl FocusHandle {
    pub(crate) fn new(handles: &Arc<RwLock<FocusMap>>) -> Self {
        let id = handles.write().handles.insert(FocusRef {
            ref_count: AtomicUsize::new(1),
            tab_index: 0,
            tab_stop: false,
        });

        Self {
            id,
            tab_index: 0,
            tab_stop: false,
            handles: handles.clone(),
        }
    }

    pub(crate) fn for_id(id: FocusId, handles: &Arc<RwLock<FocusMap>>) -> Option<Self> {
        let lock = handles.read();
        let focus = lock.handles.get(id)?;
        if atomic_incr_if_not_zero(&focus.ref_count) == 0 {
            return None;
        }
        Some(Self {
            id,
            tab_index: focus.tab_index,
            tab_stop: focus.tab_stop,
            handles: handles.clone(),
        })
    }

    /// Sets the tab index of the element associated with this handle.
    pub fn tab_index(mut self, index: isize) -> Self {
        self.tab_index = index;
        if let Some(focus) = self.handles.write().handles.get_mut(self.id) {
            focus.tab_index = index;
        }
        self
    }

    /// Sets whether the element associated with this handle is a tab stop.
    ///
    /// When `false`, the element will not be included in the tab order.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        if let Some(focus) = self.handles.write().handles.get_mut(self.id) {
            focus.tab_stop = tab_stop;
        }
        self
    }

    /// Converts this focus handle into a weak variant, which does not prevent it from being released.
    pub fn downgrade(&self) -> WeakFocusHandle {
        WeakFocusHandle {
            id: self.id,
            handles: Arc::downgrade(&self.handles),
        }
    }

    /// Moves the focus to the element associated with this handle.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(self, cx)
    }

    /// Obtains whether the element associated with this handle is currently focused.
    pub fn is_focused(&self, window: &Window) -> bool {
        self.id.is_focused(window)
    }

    /// Obtains whether the element associated with this handle contains the focused
    /// element or is itself focused.
    pub fn contains_focused(&self, window: &Window, cx: &App) -> bool {
        self.id.contains_focused(window, cx)
    }

    /// Obtains whether the element associated with this handle is contained within the
    /// focused element or is itself focused.
    pub fn within_focused(&self, window: &Window, cx: &mut App) -> bool {
        self.id.within_focused(window, cx)
    }

    /// Obtains whether this handle contains the given handle in the most recently rendered frame.
    pub fn contains(&self, other: &Self, window: &Window) -> bool {
        self.id.contains(other.id, window)
    }

    /// Dispatch an action on the element that rendered this focus handle
    pub fn dispatch_action(&self, action: &dyn Action, window: &mut Window, cx: &mut App) {
        if let Some(node_id) = window
            .rendered_frame
            .dispatch_tree
            .focusable_node_id(self.id)
        {
            window.dispatch_action_on_node(node_id, action, cx)
        }
    }
}

impl Clone for FocusHandle {
    fn clone(&self) -> Self {
        Self::for_id(self.id, &self.handles).unwrap()
    }
}

impl PartialEq for FocusHandle {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for FocusHandle {}

impl Drop for FocusHandle {
    fn drop(&mut self) {
        let handles = self.handles.upgradable_read();
        let focus = handles.handles.get(self.id).expect("focus handle missing");
        let previous_count = focus.ref_count.fetch_sub(1, SeqCst);
        assert_ne!(previous_count, 0, "over-released focus handle");
        if previous_count == 1 {
            RwLockUpgradableReadGuard::upgrade(handles)
                .dropped_handles
                .push(self.id);
        }
    }
}

/// A weak reference to a focus handle.
#[derive(Clone, Debug)]
pub struct WeakFocusHandle {
    pub(crate) id: FocusId,
    pub(crate) handles: Weak<RwLock<FocusMap>>,
}

impl WeakFocusHandle {
    /// Attempts to upgrade the [WeakFocusHandle] to a [FocusHandle].
    pub fn upgrade(&self) -> Option<FocusHandle> {
        let handles = self.handles.upgrade()?;
        FocusHandle::for_id(self.id, &handles)
    }
}

impl PartialEq for WeakFocusHandle {
    fn eq(&self, other: &WeakFocusHandle) -> bool {
        self.id == other.id
    }
}

impl Eq for WeakFocusHandle {}

impl PartialEq<FocusHandle> for WeakFocusHandle {
    fn eq(&self, other: &FocusHandle) -> bool {
        self.id == other.id
    }
}

impl PartialEq<WeakFocusHandle> for FocusHandle {
    fn eq(&self, other: &WeakFocusHandle) -> bool {
        self.id == other.id
    }
}

/// Focusable allows users of your view to easily
/// focus it (using window.focus_view(cx, view))
pub trait Focusable: 'static {
    /// Returns the focus handle associated with this view.
    fn focus_handle(&self, cx: &App) -> FocusHandle;
}

impl<V: Focusable> Focusable for Entity<V> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }
}

/// ManagedView is a view (like a Modal, Popover, Menu, etc.)
/// where the lifecycle of the view is handled by another view.
pub trait ManagedView: Focusable + EventEmitter<DismissEvent> + Render {}

impl<M: Focusable + EventEmitter<DismissEvent> + Render> ManagedView for M {}

/// Emitted by implementers of [`ManagedView`] to indicate the view should be dismissed, such as when a view is presented as a modal.
pub struct DismissEvent;

type FrameCallback = Box<dyn FnOnce(&mut Window, &mut App)>;

pub(crate) type AnyMouseListener =
    Box<dyn FnMut(&dyn Any, DispatchPhase, &mut Window, &mut App) + 'static>;

#[derive(Clone)]
pub(crate) struct CursorStyleRequest {
    pub(crate) hitbox_id: Option<HitboxId>,
    pub(crate) style: CursorStyle,
}

#[derive(Default, Eq, PartialEq)]
pub(crate) struct HitTest {
    pub(crate) ids: SmallVec<[HitboxId; 8]>,
    pub(crate) hover_hitbox_count: usize,
}

/// A type of window control area that corresponds to the platform window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowControlArea {
    /// An area that allows dragging of the platform window.
    Drag,
    /// An area that allows closing of the platform window.
    Close,
    /// An area that allows maximizing of the platform window.
    Max,
    /// An area that allows minimizing of the platform window.
    Min,
}

/// An identifier for a [Hitbox] which also includes [HitboxBehavior].
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub struct HitboxId(u64);

/// An opaque, process-unique pointer-lock ownership token.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct PointerLockId(u64);

#[derive(Copy, Clone, Debug)]
struct PointerLockState {
    id: PointerLockId,
    owner: HitboxId,
}

static NEXT_POINTER_LOCK_ID: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(1);

#[cfg(feature = "test-support")]
impl HitboxId {
    /// A placeholder HitboxId exclusively for integration testing API's that
    /// need a hitbox but where the value of the hitbox does not matter. The
    /// alternative is to make the Hitbox optional but that complicates the
    /// implementation.
    pub const fn placeholder() -> Self {
        Self(0)
    }
}

impl HitboxId {
    /// Checks if the hitbox with this ID is currently hovered. Returns `false` during keyboard
    /// input modality so that keyboard navigation suppresses hover highlights. Except when handling
    /// `ScrollEvent`, this is typically what you want when determining whether to handle mouse
    /// events or paint hover styles.
    ///
    /// See [`Hitbox::is_hovered`] for details.
    pub fn is_hovered(self, window: &Window) -> bool {
        // If this hitbox has captured the pointer, it's always considered hovered
        if window.captured_hitbox == Some(self) {
            return true;
        }
        if window.last_input_was_keyboard() {
            return false;
        }
        self.hit_test(window)
    }

    /// Checks if the hitbox with this ID is currently hovered, regardless of the last
    /// input modality used.
    ///
    /// See [`HitboxId::is_hovered`] for more details.
    pub(crate) fn is_hovered_ignoring_last_input(self, window: &Window) -> bool {
        // If this hitbox has captured the pointer, it's always considered hovered
        if window.captured_hitbox == Some(self) {
            return true;
        }
        self.hit_test(window)
    }

    fn hit_test(self, window: &Window) -> bool {
        let hit_test = &window.mouse_hit_test;
        for id in hit_test.ids.iter().take(hit_test.hover_hitbox_count) {
            if self == *id {
                return true;
            }
        }
        false
    }

    /// Checks if the hitbox with this ID contains the mouse and should handle scroll events.
    /// Typically this should only be used when handling `ScrollEvent`, and otherwise
    /// `is_hovered` should be used. See the documentation of `Hitbox::is_hovered` for details about
    /// this distinction.
    pub fn should_handle_scroll(self, window: &Window) -> bool {
        window.mouse_hit_test.ids.contains(&self)
    }

    fn next(mut self) -> HitboxId {
        HitboxId(self.0.wrapping_add(1))
    }
}

/// A rounded clip captured in window coordinates for descendant painting and hit testing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoundedContentMask {
    pub shape_axes: Point<f32>,
    pub bounds: Bounds<Pixels>,
    pub radii: crate::Corners<Pixels>,
}
impl RoundedContentMask {
    fn transformed(self, transform: crate::scene::ElementScale) -> Self {
        let factor = transform.shape_length_factor();
        let axes = transform.shape_axes();
        Self {
            bounds: transform.bounds(self.bounds),
            radii: self.radii.map(|radius| *radius * factor),
            shape_axes: point(self.shape_axes.x * axes.x, self.shape_axes.y * axes.y),
        }
    }
    fn contains(self, point: Point<Pixels>) -> bool {
        if self.shape_axes.x <= 0. || self.shape_axes.y <= 0. { return false; }
        let local_point = crate::point(
            self.bounds.origin.x + (point.x - self.bounds.origin.x) / self.shape_axes.x,
            self.bounds.origin.y + (point.y - self.bounds.origin.y) / self.shape_axes.y,
        );
        let local = Self { bounds: Bounds::new(self.bounds.origin,
            size(self.bounds.size.width / self.shape_axes.x, self.bounds.size.height / self.shape_axes.y)),
            shape_axes: crate::point(1., 1.), ..self };
        local.contains_local(local_point)
    }
    fn contains_local(self, point: Point<Pixels>) -> bool {
        if !self.bounds.contains(&point) {
            return false;
        }
        let min = self.bounds.origin;
        let max = self.bounds.bottom_right();
        for (center, radius, in_corner) in [
            (
                crate::point(min.x + self.radii.top_left, min.y + self.radii.top_left),
                self.radii.top_left,
                point.x < min.x + self.radii.top_left && point.y < min.y + self.radii.top_left,
            ),
            (
                crate::point(max.x - self.radii.top_right, min.y + self.radii.top_right),
                self.radii.top_right,
                point.x > max.x - self.radii.top_right && point.y < min.y + self.radii.top_right,
            ),
            (
                crate::point(
                    max.x - self.radii.bottom_right,
                    max.y - self.radii.bottom_right,
                ),
                self.radii.bottom_right,
                point.x > max.x - self.radii.bottom_right
                    && point.y > max.y - self.radii.bottom_right,
            ),
            (
                crate::point(
                    min.x + self.radii.bottom_left,
                    max.y - self.radii.bottom_left,
                ),
                self.radii.bottom_left,
                point.x < min.x + self.radii.bottom_left
                    && point.y > max.y - self.radii.bottom_left,
            ),
        ] {
            if in_corner {
                let dx = f32::from(point.x - center.x);
                let dy = f32::from(point.y - center.y);
                if dx * dx + dy * dy > f32::from(radius).powi(2) {
                    return false;
                }
            }
        }
        true
    }
}

/// A rectangular region that potentially blocks hitboxes inserted prior.
/// See [Window::insert_hitbox] for more details.
#[derive(Clone, Debug, Deref)]
pub struct Hitbox {
    /// A unique identifier for the hitbox.
    pub id: HitboxId,
    /// The bounds of the hitbox.
    #[deref]
    pub bounds: Bounds<Pixels>,
    /// The content mask when the hitbox was inserted.
    pub content_mask: ContentMask<Pixels>,
    rounded_masks: Vec<RoundedContentMask>,
    /// Flags that specify hitbox behavior.
    pub behavior: HitboxBehavior,
}

impl Hitbox {
    /// Checks if the hitbox is currently hovered. Returns `false` during keyboard input modality
    /// so that keyboard navigation suppresses hover highlights. Except when handling
    /// `ScrollEvent`, this is typically what you want when determining whether to handle mouse
    /// events or paint hover styles.
    ///
    /// This can return `false` even when the hitbox contains the mouse, if a hitbox in front of
    /// this sets `HitboxBehavior::BlockMouse` (`InteractiveElement::occlude`) or
    /// `HitboxBehavior::BlockMouseExceptScroll` (`InteractiveElement::block_mouse_except_scroll`),
    /// or if the current input modality is keyboard (see [`Window::last_input_was_keyboard`]).
    ///
    /// Handling of `ScrollEvent` should typically use `should_handle_scroll` instead.
    /// Concretely, this is due to use-cases like overlays that cause the elements under to be
    /// non-interactive while still allowing scrolling. More abstractly, this is because
    /// `is_hovered` is about element interactions directly under the mouse - mouse moves, clicks,
    /// hover styling, etc. In contrast, scrolling is about finding the current outer scrollable
    /// container.
    pub fn is_hovered(&self, window: &Window) -> bool {
        self.id.is_hovered(window)
    }

    /// Checks whether this hitbox would be hovered at `position`, regardless of the current input
    /// modality or mouse position.
    pub fn is_hovered_at(&self, position: Point<Pixels>, window: &Window) -> bool {
        let hit_test = window.rendered_frame.hit_test(position);
        hit_test
            .ids
            .iter()
            .take(hit_test.hover_hitbox_count)
            .any(|id| self.id == *id)
    }

    /// Checks if the hitbox contains the mouse and should handle scroll events. Typically this
    /// should only be used when handling `ScrollEvent`, and otherwise `is_hovered` should be
    /// used. See the documentation of `Hitbox::is_hovered` for details about this distinction.
    ///
    /// This can return `false` even when the hitbox contains the mouse, if a hitbox in front of
    /// this sets `HitboxBehavior::BlockMouse` (`InteractiveElement::occlude`).
    pub fn should_handle_scroll(&self, window: &Window) -> bool {
        self.id.should_handle_scroll(window)
    }
}

/// How the hitbox affects mouse behavior.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum HitboxBehavior {
    /// Normal hitbox mouse behavior, doesn't affect mouse handling for other hitboxes.
    #[default]
    Normal,

    /// Excludes only this hitbox from pointer targeting. Child and sibling hitboxes,
    /// keyboard focus, and accessibility registration remain independent.
    IgnorePointer,

    /// All hitboxes behind this hitbox will be ignored and so will have `hitbox.is_hovered() ==
    /// false` and `hitbox.should_handle_scroll() == false`. Typically for elements this causes
    /// skipping of all mouse events, hover styles, and tooltips. This flag is set by
    /// [`InteractiveElement::occlude`].
    ///
    /// For mouse handlers that check those hitboxes, this behaves the same as registering a
    /// bubble-phase handler for every mouse event type:
    ///
    /// ```ignore
    /// window.on_mouse_event(move |_: &EveryMouseEventTypeHere, phase, window, cx| {
    ///     if phase == DispatchPhase::Capture && hitbox.is_hovered(window) {
    ///         cx.stop_propagation();
    ///     }
    /// })
    /// ```
    ///
    /// This has effects beyond event handling - any use of hitbox checking, such as hover
    /// styles and tooltips. These other behaviors are the main point of this mechanism. An
    /// alternative might be to not affect mouse event handling - but this would allow
    /// inconsistent UI where clicks and moves interact with elements that are not considered to
    /// be hovered.
    BlockMouse,

    /// All hitboxes behind this hitbox will have `hitbox.is_hovered() == false`, even when
    /// `hitbox.should_handle_scroll() == true`. Typically for elements this causes all mouse
    /// interaction except scroll events to be ignored - see the documentation of
    /// [`Hitbox::is_hovered`] for details. This flag is set by
    /// [`InteractiveElement::block_mouse_except_scroll`].
    ///
    /// For mouse handlers that check those hitboxes, this behaves the same as registering a
    /// bubble-phase handler for every mouse event type **except** `ScrollEvent`:
    ///
    /// ```ignore
    /// window.on_mouse_event(move |_: &EveryMouseEventTypeExceptScroll, phase, window, cx| {
    ///     if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
    ///         cx.stop_propagation();
    ///     }
    /// })
    /// ```
    ///
    /// See the documentation of [`Hitbox::is_hovered`] for details of why `ScrollEvent` is
    /// handled differently than other mouse events. If also blocking these scroll events is
    /// desired, then a `cx.stop_propagation()` handler like the one above can be used.
    ///
    /// This has effects beyond event handling - this affects any use of `is_hovered`, such as
    /// hover styles and tooltips. These other behaviors are the main point of this mechanism.
    /// An alternative might be to not affect mouse event handling - but this would allow
    /// inconsistent UI where clicks and moves interact with elements that are not considered to
    /// be hovered.
    BlockMouseExceptScroll,
}

/// An identifier for a tooltip.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub struct TooltipId(usize);

impl TooltipId {
    /// Checks if the tooltip is currently hovered.
    pub fn is_hovered(&self, window: &Window) -> bool {
        window
            .tooltip_bounds
            .as_ref()
            .is_some_and(|tooltip_bounds| {
                tooltip_bounds.id == *self
                    && tooltip_bounds.bounds.contains(&window.mouse_position())
            })
    }
}

pub(crate) struct TooltipBounds {
    id: TooltipId,
    bounds: Bounds<Pixels>,
}

#[derive(Clone)]
pub(crate) struct TooltipRequest {
    id: TooltipId,
    tooltip: AnyTooltip,
}

/// The ids of the elements being drawn, root first, with the hash of every
/// prefix alongside: a [`GlobalElementId`] for the current element is then
/// the ids cloned out and the hash on top of the stack, without walking the
/// path — the ids of every ancestor, string names byte by byte — for each
/// element on every frame.
#[derive(Clone, Default)]
pub(crate) struct ElementIdStack {
    ids: SmallVec<[ElementId; 32]>,
    hashes: SmallVec<[u64; 32]>,
}

impl ElementIdStack {
    pub(crate) fn push(&mut self, id: ElementId) {
        self.hashes.push(crate::extend_path_hash(self.hash(), &id));
        self.ids.push(id);
    }

    pub(crate) fn pop(&mut self) -> Option<ElementId> {
        self.hashes.pop();
        self.ids.pop()
    }

    pub(crate) fn clear(&mut self) {
        self.ids.clear();
        self.hashes.clear();
    }

    /// The hash of the whole path on the stack.
    fn hash(&self) -> u64 {
        self.hashes
            .last()
            .copied()
            .unwrap_or(crate::EMPTY_PATH_HASH)
    }

    pub(crate) fn global_id(&self) -> GlobalElementId {
        GlobalElementId::with_hash(&self.ids, self.hash())
    }
}

impl std::ops::Deref for ElementIdStack {
    type Target = [ElementId];

    fn deref(&self) -> &Self::Target {
        &self.ids
    }
}

/// A typed context value held by an element subtree. Concrete consumers always
/// retrieve their own type; type erasure stays inside the rendering framework.
trait ElementContextValue: Any {
    fn as_any(&self) -> &dyn Any;
    fn equals(&self, other: &dyn ElementContextValue) -> bool;
}
impl<T: Any + PartialEq> ElementContextValue for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn equals(&self, other: &dyn ElementContextValue) -> bool {
        other
            .as_any()
            .downcast_ref::<T>()
            .is_some_and(|value| self == value)
    }
}
#[derive(Clone, PartialEq)]
struct A11yHiddenContent;

#[derive(Clone, Default)]
pub(crate) struct ElementContextSnapshot(Vec<Rc<dyn ElementContextValue>>);
impl PartialEq for ElementContextSnapshot {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .zip(&other.0)
                .all(|(a, b)| a.equals(b.as_ref()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct A11yOwnerBinding {
    root_type: TypeId,
    owner: SharedString,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub(crate) struct A11yOwnerSnapshot(Vec<A11yOwnerBinding>);

pub(crate) struct DeferredDraw {
    transform: crate::scene::ElementScale,
    rounded_masks: Vec<RoundedContentMask>,
    inert_content_depth: usize,
    pointer_events_disabled_depth: usize,
    current_view: EntityId,
    priority: usize,
    parent_node: DispatchNodeId,
    element_id_stack: ElementIdStack,
    text_style_stack: Vec<TextStyleRefinement>,
    element_contexts: ElementContextSnapshot,
    a11y_owners: A11yOwnerSnapshot,
    a11y_parent_path: A11yParentPath,
    content_mask: Option<ContentMask<Pixels>>,
    rem_size: Pixels,
    element: Option<AnyElement>,
    absolute_offset: Point<Pixels>,
    prepaint_range: Range<PrepaintStateIndex>,
    paint_range: Range<PaintIndex>,
}

pub(crate) struct Frame {
    pub(crate) focus: Option<FocusId>,
    pub(crate) window_active: bool,
    pub(crate) element_states: FxHashMap<(GlobalElementId, TypeId), ElementStateBox>,
    accessed_element_states: Vec<(GlobalElementId, TypeId)>,
    pub(crate) mouse_listeners: Vec<Option<AnyMouseListener>>,
    pub(crate) dispatch_tree: DispatchTree,
    pub(crate) scene: Scene,
    paint_scopes: FxHashMap<u64, Arc<Scene>>,
    pub(crate) composition_surface_starts: Vec<(crate::CompositionSurfaceId, usize)>,
    pub(crate) hitboxes: Vec<Hitbox>,
    pub(crate) window_control_hitboxes: Vec<(WindowControlArea, Hitbox)>,
    pub(crate) deferred_draws: Vec<DeferredDraw>,
    pub(crate) input_handlers: Vec<Option<PlatformInputHandler>>,
    pub(crate) tooltip_requests: Vec<Option<TooltipRequest>>,
    pub(crate) cursor_styles: Vec<CursorStyleRequest>,
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) debug_bounds: FxHashMap<String, Bounds<Pixels>>,
    #[cfg(any(test, feature = "test-support"))]
    debug_bounds_records: Vec<(String, Bounds<Pixels>)>,
    #[cfg(any(feature = "inspector", debug_assertions))]
    pub(crate) next_inspector_instance_ids: FxHashMap<Rc<crate::InspectorElementPath>, usize>,
    #[cfg(any(feature = "inspector", debug_assertions))]
    pub(crate) inspector_hitboxes: FxHashMap<HitboxId, crate::InspectorElementId>,
    pub(crate) tab_stops: TabStopMap,
}

#[derive(Clone, Default)]
pub(crate) struct PrepaintStateIndex {
    a11y_node_index: usize,
    a11y_owned_relation_index: usize,
    hitboxes_index: usize,
    tooltips_index: usize,
    deferred_draws_index: usize,
    dispatch_tree_index: usize,
    accessed_element_states_index: usize,
    line_layout_index: LineLayoutIndex,
}

#[derive(Clone, Default)]
pub(crate) struct PaintIndex {
    scene_scope: u64,
    scene_index: usize,
    #[cfg(any(test, feature = "test-support"))]
    debug_bounds_index: usize,
    mouse_listeners_index: usize,
    input_handlers_index: usize,
    cursor_styles_index: usize,
    accessed_element_states_index: usize,
    tab_handle_index: usize,
    line_layout_index: LineLayoutIndex,
}

impl Frame {
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn record_debug_bounds(&mut self, selector: String, bounds: Bounds<Pixels>) {
        self.debug_bounds.insert(selector.clone(), bounds);
        self.debug_bounds_records.push((selector, bounds));
    }

    pub(crate) fn new(dispatch_tree: DispatchTree) -> Self {
        Frame {
            focus: None,
            window_active: false,
            element_states: FxHashMap::default(),
            accessed_element_states: Vec::new(),
            mouse_listeners: Vec::new(),
            dispatch_tree,
            scene: Scene::default(),
            paint_scopes: FxHashMap::default(),
            composition_surface_starts: Vec::new(),
            hitboxes: Vec::new(),
            window_control_hitboxes: Vec::new(),
            deferred_draws: Vec::new(),
            input_handlers: Vec::new(),
            tooltip_requests: Vec::new(),
            cursor_styles: Vec::new(),

            #[cfg(any(test, feature = "test-support"))]
            debug_bounds: FxHashMap::default(),
            #[cfg(any(test, feature = "test-support"))]
            debug_bounds_records: Vec::new(),

            #[cfg(any(feature = "inspector", debug_assertions))]
            next_inspector_instance_ids: FxHashMap::default(),

            #[cfg(any(feature = "inspector", debug_assertions))]
            inspector_hitboxes: FxHashMap::default(),
            tab_stops: TabStopMap::default(),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.element_states.clear();
        self.accessed_element_states.clear();
        self.mouse_listeners.clear();
        self.dispatch_tree.clear();
        self.scene.clear();
        self.paint_scopes.clear();
        self.composition_surface_starts.clear();
        self.input_handlers.clear();
        self.tooltip_requests.clear();
        self.cursor_styles.clear();
        self.hitboxes.clear();
        self.window_control_hitboxes.clear();
        self.deferred_draws.clear();
        self.tab_stops.clear();
        self.focus = None;

        #[cfg(any(test, feature = "test-support"))]
        {
            self.debug_bounds.clear();
            self.debug_bounds_records.clear();
        }

        #[cfg(any(feature = "inspector", debug_assertions))]
        {
            self.next_inspector_instance_ids.clear();
            self.inspector_hitboxes.clear();
        }
    }

    pub(crate) fn cursor_style(&self, window: &Window) -> Option<CursorStyle> {
        self.cursor_styles
            .iter()
            .rev()
            .fold_while(None, |style, request| match request.hitbox_id {
                None => Done(Some(request.style)),
                Some(hitbox_id) => Continue(style.or_else(|| {
                    hitbox_id
                        .is_hovered_ignoring_last_input(window)
                        .then_some(request.style)
                })),
            })
            .into_inner()
    }

    pub(crate) fn hit_test(&self, position: Point<Pixels>) -> HitTest {
        let mut set_hover_hitbox_count = false;
        let mut hit_test = HitTest::default();
        for hitbox in self.hitboxes.iter().rev() {
            if hitbox.behavior == HitboxBehavior::IgnorePointer {
                continue;
            }
            let bounds = hitbox.bounds.intersect(&hitbox.content_mask.bounds);
            if !bounds.is_empty()
                && bounds.contains(&position)
                && hitbox
                    .rounded_masks
                    .iter()
                    .all(|mask| mask.contains(position))
            {
                hit_test.ids.push(hitbox.id);
                if !set_hover_hitbox_count
                    && hitbox.behavior == HitboxBehavior::BlockMouseExceptScroll
                {
                    hit_test.hover_hitbox_count = hit_test.ids.len();
                    set_hover_hitbox_count = true;
                }
                if hitbox.behavior == HitboxBehavior::BlockMouse {
                    break;
                }
            }
        }
        if !set_hover_hitbox_count {
            hit_test.hover_hitbox_count = hit_test.ids.len();
        }
        hit_test
    }

    pub(crate) fn focus_path(&self) -> SmallVec<[FocusId; 8]> {
        self.focus
            .map(|focus_id| self.dispatch_tree.focus_path(focus_id))
            .unwrap_or_default()
    }

    pub(crate) fn finish(&mut self, prev_frame: &mut Self) {
        for element_state_key in &self.accessed_element_states {
            if let Some((element_state_key, element_state)) =
                prev_frame.element_states.remove_entry(element_state_key)
            {
                self.element_states.insert(element_state_key, element_state);
            }
        }

        self.scene.finish();
        self.scene.collect_paint_scopes(&mut self.paint_scopes);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
enum InputModality {
    Mouse,
    Keyboard,
    Touch,
}

struct WindowCompositionState {
    tree: crate::CompositionTree,
    platform_surfaces:
        FxHashMap<crate::CompositionSurfaceId, Rc<dyn crate::PlatformSurfaceAttachment>>,
    base_surface: crate::CompositionSurfaceId,
    overlay_surface: crate::CompositionSurfaceId,
    geometry_dirty: Rc<Cell<bool>>,
}

impl WindowCompositionState {
    fn new() -> anyhow::Result<Self> {
        let mut tree = crate::CompositionTree::new();
        let base_surface = tree.insert(crate::CompositionSurfaceKind::Gpui, None)?;
        let overlay_surface = tree.insert(crate::CompositionSurfaceKind::Gpui, None)?;
        Ok(Self {
            tree,
            platform_surfaces: FxHashMap::default(),
            base_surface,
            overlay_surface,
            geometry_dirty: Rc::new(Cell::new(false)),
        })
    }
}

struct ManagedPlatformSurface {
    platform_surface: Rc<dyn crate::PlatformSurfaceAttachment>,
    bounds: Cell<Bounds<DevicePixels>>,
    geometry_dirty: Rc<Cell<bool>>,
}

impl crate::PlatformSurfaceAttachment for ManagedPlatformSurface {
    fn set_bounds(&self, bounds: Bounds<DevicePixels>) -> anyhow::Result<()> {
        self.platform_surface.set_bounds(bounds)?;
        self.bounds.set(bounds);
        self.geometry_dirty.set(true);
        Ok(())
    }

    fn bounds(&self) -> Bounds<DevicePixels> {
        self.bounds.get()
    }

    fn set_parent_origin(&self, origin: Point<DevicePixels>) -> anyhow::Result<()> {
        self.platform_surface.set_parent_origin(origin)
    }

    fn compositor_recreated(&self, platform_context: &dyn Any) -> anyhow::Result<()> {
        self.platform_surface.compositor_recreated(platform_context)
    }

    fn set_compositor_recreated_callback(
        &self,
        callback: Rc<dyn Fn(Box<dyn Any>) -> anyhow::Result<()>>,
    ) -> anyhow::Result<()> {
        self.platform_surface
            .set_compositor_recreated_callback(callback)
    }

    fn set_visible(&self, visible: bool) -> anyhow::Result<()> {
        self.platform_surface.set_visible(visible)
    }

    fn platform_handle(&self) -> anyhow::Result<Box<dyn Any>> {
        self.platform_surface.platform_handle()
    }
}

struct WindowCompositionSurfaceInner {
    id: crate::CompositionSurfaceId,
    platform_surface: Option<Rc<dyn crate::PlatformSurfaceAttachment>>,
}

/// A stable handle to a surface in a window composition tree.
#[derive(Clone)]
pub struct WindowCompositionSurface(Rc<WindowCompositionSurfaceInner>);

impl WindowCompositionSurface {
    /// Returns this surface's stable identity.
    pub fn id(&self) -> crate::CompositionSurfaceId {
        self.0.id
    }

    /// Returns the platform surface used to attach native content.
    pub fn platform_surface(&self) -> anyhow::Result<&dyn crate::PlatformSurfaceAttachment> {
        self.0
            .platform_surface
            .as_deref()
            .context("this composition surface is rendered by GPUI")
    }
}

/// Controls the surface tree composited into a window.
pub struct WindowComposition<'a> {
    platform_window: &'a dyn PlatformWindow,
    state: Rc<RefCell<WindowCompositionState>>,
}

impl WindowComposition<'_> {
    /// Returns the GPUI surface initially rendered below native content.
    pub fn base_surface(&self) -> crate::CompositionSurfaceId {
        self.state.borrow().base_surface
    }

    /// Returns the GPUI surface initially rendered above native content.
    pub fn overlay_surface(&self) -> crate::CompositionSurfaceId {
        self.state.borrow().overlay_surface
    }

    /// Routes pointer input outside these window-local bounds to lower surfaces.
    pub fn set_overlay_input_bounds(&self, bounds: Bounds<Pixels>) -> anyhow::Result<()> {
        self.platform_window
            .set_composition_input_bounds(self.overlay_surface(), bounds)
    }

    /// Creates a platform-native surface as a root of the composition tree.
    pub fn create_native_surface(&self) -> anyhow::Result<WindowCompositionSurface> {
        self.create_platform_surface(crate::CompositionSurfaceKind::Native, None)
    }

    /// Registers an externally produced GPU surface as a root of the
    /// composition tree.
    ///
    /// The producer owns the platform attachment and its synchronization. GPUI
    /// owns its placement in the window composition tree.
    pub fn create_external_gpu_surface(
        &self,
        platform_surface: Rc<dyn crate::PlatformSurfaceAttachment>,
    ) -> anyhow::Result<WindowCompositionSurface> {
        self.register_platform_surface(
            crate::CompositionSurfaceKind::ExternalGpu,
            None,
            platform_surface,
        )
    }

    /// Creates another GPUI-rendered surface in the composition tree.
    pub fn create_gpui_surface(
        &self,
        parent: Option<crate::CompositionSurfaceId>,
    ) -> anyhow::Result<WindowCompositionSurface> {
        let id = self
            .state
            .borrow_mut()
            .tree
            .insert(crate::CompositionSurfaceKind::Gpui, parent)?;
        if let Err(error) = self.synchronize_platform_order() {
            self.state.borrow_mut().tree.remove(id)?;
            self.synchronize_platform_order().log_err();
            return Err(error);
        }
        Ok(self.surface_handle(id, None))
    }

    /// Places `surface` immediately above `sibling`.
    pub fn place_above(
        &self,
        surface: crate::CompositionSurfaceId,
        sibling: crate::CompositionSurfaceId,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            surface != self.state.borrow().base_surface,
            "the GPUI base surface cannot be reordered"
        );
        let previous_tree = self.state.borrow().tree.clone();
        self.state.borrow_mut().tree.place_above(surface, sibling)?;
        if let Err(error) = self.synchronize_platform_order() {
            self.state.borrow_mut().tree = previous_tree;
            self.synchronize_platform_order().log_err();
            return Err(error);
        }
        Ok(())
    }

    /// Places `surface` immediately below `sibling`.
    pub fn place_below(
        &self,
        surface: crate::CompositionSurfaceId,
        sibling: crate::CompositionSurfaceId,
    ) -> anyhow::Result<()> {
        let base_surface = self.state.borrow().base_surface;
        anyhow::ensure!(
            surface != base_surface && sibling != base_surface,
            "surfaces cannot be placed below or move the GPUI base surface"
        );
        let previous_tree = self.state.borrow().tree.clone();
        self.state.borrow_mut().tree.place_below(surface, sibling)?;
        if let Err(error) = self.synchronize_platform_order() {
            self.state.borrow_mut().tree = previous_tree;
            self.synchronize_platform_order().log_err();
            return Err(error);
        }
        Ok(())
    }

    /// Moves `surface` under a new parent, placing it above existing children.
    pub fn reparent(
        &self,
        surface: crate::CompositionSurfaceId,
        parent: Option<crate::CompositionSurfaceId>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            surface != self.state.borrow().base_surface,
            "the GPUI base surface cannot be reparented"
        );
        let previous_tree = self.state.borrow().tree.clone();
        self.state.borrow_mut().tree.reparent(surface, parent)?;
        if let Err(error) = self.synchronize_platform_order() {
            self.state.borrow_mut().tree = previous_tree;
            self.synchronize_platform_order().log_err();
            return Err(error);
        }
        Ok(())
    }

    /// Removes a surface while preserving its children at the removed
    /// surface's previous position.
    pub fn remove_surface(&self, surface: crate::CompositionSurfaceId) -> anyhow::Result<()> {
        let mut state = self.state.borrow_mut();
        if surface == state.base_surface || surface == state.overlay_surface {
            anyhow::bail!("the default GPUI composition surfaces cannot be removed");
        }
        let previous_tree = state.tree.clone();
        let platform_surface = state.platform_surfaces.get(&surface).cloned();
        if let Some(platform_surface) = &platform_surface {
            platform_surface.set_visible(false)?;
        }
        state.tree.remove(surface)?;
        state.platform_surfaces.remove(&surface);
        drop(state);
        if let Err(error) = self.synchronize_platform_order() {
            let mut state = self.state.borrow_mut();
            state.tree = previous_tree;
            if let Some(platform_surface) = platform_surface {
                platform_surface.set_visible(true).log_err();
                state.platform_surfaces.insert(surface, platform_surface);
            }
            drop(state);
            self.synchronize_platform_order().log_err();
            return Err(error);
        }
        Ok(())
    }

    /// Returns the renderer kind for a surface.
    pub fn surface_kind(
        &self,
        surface: crate::CompositionSurfaceId,
    ) -> anyhow::Result<crate::CompositionSurfaceKind> {
        self.state.borrow().tree.kind(surface)
    }

    /// Returns a surface's parent.
    pub fn parent(
        &self,
        surface: crate::CompositionSurfaceId,
    ) -> anyhow::Result<Option<crate::CompositionSurfaceId>> {
        self.state.borrow().tree.parent(surface)
    }

    /// Returns the ordered children of a surface, or the root surfaces when
    /// `parent` is `None`.
    pub fn children(
        &self,
        parent: Option<crate::CompositionSurfaceId>,
    ) -> anyhow::Result<Vec<crate::CompositionSurfaceId>> {
        Ok(self.state.borrow().tree.children(parent)?.to_vec())
    }

    fn create_platform_surface(
        &self,
        kind: crate::CompositionSurfaceKind,
        parent: Option<crate::CompositionSurfaceId>,
    ) -> anyhow::Result<WindowCompositionSurface> {
        let platform_surface = self.platform_window.create_native_surface()?;
        self.register_platform_surface(kind, parent, platform_surface)
    }

    fn register_platform_surface(
        &self,
        kind: crate::CompositionSurfaceKind,
        parent: Option<crate::CompositionSurfaceId>,
        platform_surface: Rc<dyn crate::PlatformSurfaceAttachment>,
    ) -> anyhow::Result<WindowCompositionSurface> {
        let initial_bounds = platform_surface.bounds();
        let geometry_dirty = self.state.borrow().geometry_dirty.clone();
        let platform_surface: Rc<dyn crate::PlatformSurfaceAttachment> =
            Rc::new(ManagedPlatformSurface {
                platform_surface,
                bounds: Cell::new(initial_bounds),
                geometry_dirty,
            });
        let mut state = self.state.borrow_mut();
        let id = state.tree.insert(kind, parent)?;
        if parent.is_none() {
            let overlay_surface = state.overlay_surface;
            state.tree.place_below(id, overlay_surface)?;
        }
        state.platform_surfaces.insert(id, platform_surface.clone());
        drop(state);
        if let Err(error) = self.synchronize_platform_order() {
            platform_surface.set_visible(false).log_err();
            let mut state = self.state.borrow_mut();
            state.platform_surfaces.remove(&id);
            state.tree.remove(id)?;
            drop(state);
            self.synchronize_platform_order().log_err();
            return Err(error);
        }
        Ok(self.surface_handle(id, Some(platform_surface)))
    }

    fn surface_handle(
        &self,
        id: crate::CompositionSurfaceId,
        platform_surface: Option<Rc<dyn crate::PlatformSurfaceAttachment>>,
    ) -> WindowCompositionSurface {
        WindowCompositionSurface(Rc::new(WindowCompositionSurfaceInner {
            id,
            platform_surface,
        }))
    }

    fn synchronize_platform_order(&self) -> anyhow::Result<()> {
        let state = self.state.borrow();
        let mut origins = FxHashMap::default();
        let mut surfaces = Vec::new();
        for id in state.tree.flattened() {
            let parent = state.tree.parent(id)?;
            let parent_origin = parent
                .and_then(|parent| origins.get(&parent).copied())
                .unwrap_or_default();
            let content = match state.tree.kind(id)? {
                crate::CompositionSurfaceKind::Gpui => {
                    crate::PlatformCompositionSurfaceContent::Gpui
                }
                crate::CompositionSurfaceKind::Native => {
                    crate::PlatformCompositionSurfaceContent::Native(
                        state
                            .platform_surfaces
                            .get(&id)
                            .context("native composition surface is missing")?
                            .clone(),
                    )
                }
                crate::CompositionSurfaceKind::ExternalGpu => {
                    crate::PlatformCompositionSurfaceContent::ExternalGpu(
                        state
                            .platform_surfaces
                            .get(&id)
                            .context("external GPU composition surface is missing")?
                            .clone(),
                    )
                }
            };
            let window_origin = match &content {
                crate::PlatformCompositionSurfaceContent::Gpui => Point::default(),
                crate::PlatformCompositionSurfaceContent::Native(platform_surface)
                | crate::PlatformCompositionSurfaceContent::ExternalGpu(platform_surface) => {
                    platform_surface.bounds().origin
                }
            };
            let window_bounds = match &content {
                crate::PlatformCompositionSurfaceContent::Gpui => None,
                crate::PlatformCompositionSurfaceContent::Native(platform_surface)
                | crate::PlatformCompositionSurfaceContent::ExternalGpu(platform_surface) => {
                    Some(platform_surface.bounds())
                }
            };
            origins.insert(id, window_origin);
            surfaces.push(crate::PlatformCompositionSurface {
                id,
                parent,
                window_origin,
                parent_origin,
                window_bounds,
                content,
            });
        }
        self.platform_window.set_composition_order(&surfaces)?;
        state.geometry_dirty.set(false);
        Ok(())
    }
}

/// Replaceable border-box limits for one layout node in the current frame.
/// `None` removes the corresponding dynamic limit, retaining the original user
/// style and independent hard caps. Percentages resolve against `containing_block`.
/// Limits use logical pixels; hard maximums take precedence over conflicting minimums.
#[derive(Clone, Copy, Debug)]
pub struct LayoutConstraints {
    /// Dynamic lower bounds; an absent axis removes only its dynamic minimum.
    pub minimum: Size<Option<Pixels>>,
    /// Dynamic upper bounds; an absent axis retains only user and independent caps.
    pub maximum: Size<Option<Pixels>>,
    /// Fixed logical containing size used to resolve relative user constraints.
    pub containing_block: Size<Pixels>,
}

#[derive(Clone, Copy, PartialEq)]
struct StickyScrollport(Bounds<Pixels>);

fn sticky_axis_offset(
    normal: Range<Pixels>,
    containing: Range<Pixels>,
    viewport: Range<Pixels>,
    insets: (Option<Pixels>, Option<Pixels>),
) -> Pixels {
    if insets.0.is_none() && insets.1.is_none() {
        return Pixels::ZERO;
    }
    let start = viewport.start + insets.0.unwrap_or(Pixels::ZERO);
    let end = (viewport.end - insets.1.unwrap_or(Pixels::ZERO))
        .max(start + normal.end - normal.start);
    let mut offset = Pixels::ZERO;
    if insets.1.is_some() && normal.end > end {
        offset = end - normal.end;
    }
    if insets.0.is_some() && normal.start + offset < start {
        offset = start - normal.start;
    }
    if offset > Pixels::ZERO {
        offset.min((containing.end - normal.end).max(Pixels::ZERO))
    } else {
        offset.max((containing.start - normal.start).min(Pixels::ZERO))
    }
}

/// Holds the state for a specific window.
pub struct Window {
    pub(crate) handle: AnyWindowHandle,
    pub(crate) invalidator: WindowInvalidator,
    pub(crate) removed: bool,
    pub(crate) platform_window: Box<dyn PlatformWindow>,
    composition: Rc<RefCell<WindowCompositionState>>,
    pub(crate) display_id: Option<DisplayId>,
    pub(crate) display_observers: SubscriberSet<(), AnyObserver>,
    is_resizable: bool,
    is_minimizable: bool,
    sprite_atlas: Arc<dyn PlatformAtlas>,
    text_system: Arc<WindowTextSystem>,
    text_rendering_mode: Rc<Cell<TextRenderingMode>>,
    rem_size: Pixels,
    /// The stack of override values for the window's rem size.
    ///
    /// This is used by `with_rem_size` to allow rendering an element tree with
    /// a given rem size.
    rem_size_override_stack: SmallVec<[Pixels; 8]>,
    pub(crate) viewport_size: Size<Pixels>,
    layout_engine: Option<TaffyLayoutEngine>,
    pub(crate) root: Option<AnyView>,
    pub(crate) element_id_stack: ElementIdStack,
    pub(crate) text_style_stack: Vec<TextStyleRefinement>,
    pub(crate) element_contexts: ElementContextSnapshot,
    pub(crate) a11y_owners: A11yOwnerSnapshot,
    owned_states: FxHashMap<TypeId, Rc<dyn Any>>,
    pub(crate) rendered_entity_stack: Vec<EntityId>,
    pub(crate) element_offset_stack: Vec<Point<Pixels>>,
    pub(crate) element_scale: crate::scene::ElementScale,
    inert_content_depth: usize,
    pointer_events_disabled_depth: usize,
    pub(crate) element_opacity: f32,
    pub(crate) content_mask_stack: Vec<ContentMask<Pixels>>,
    pub(crate) rounded_content_masks: Vec<RoundedContentMask>,
    pub(crate) requested_autoscroll: Option<Bounds<Pixels>>,
    /// The [`TextInputConfiguration`] most recently forwarded to the platform
    /// window, so that only actual changes are forwarded (reconfiguring a live
    /// input session can restart the IME connection).
    last_text_input_configuration: Option<TextInputConfiguration>,
    focused_text_input: Option<FocusId>,
    action_invocation: Option<ActionInvocation>,
    pub(crate) image_cache_stack: Vec<AnyImageCache>,
    pub(crate) rendered_frame: Frame,
    pub(crate) next_frame: Frame,
    next_paint_scope: u64,
    next_hitbox_id: HitboxId,
    pub(crate) next_tooltip_id: TooltipId,
    pub(crate) tooltip_bounds: Option<TooltipBounds>,
    pub(crate) next_frame_callbacks: Rc<RefCell<Vec<FrameCallback>>>,
    pub(crate) dirty_views: FxHashSet<EntityId>,
    focus_listeners: SubscriberSet<(), AnyWindowFocusListener>,
    pub(crate) focus_lost_listeners: SubscriberSet<(), AnyObserver>,
    focus_lost_path: SmallVec<[FocusId; 8]>,
    default_prevented: bool,
    scroll_gesture_owner: Option<crate::ScrollHandle>,
    mouse_position: Point<Pixels>,
    mouse_hit_test: HitTest,
    modifiers: Modifiers,
    capslock: Capslock,
    scale_factor: f32,
    pub(crate) bounds_observers: SubscriberSet<(), AnyObserver>,
    appearance: WindowAppearance,
    pub(crate) appearance_observers: SubscriberSet<(), AnyObserver>,
    pub(crate) button_layout_observers: SubscriberSet<(), AnyObserver>,
    active: Rc<Cell<bool>>,
    visibility: WindowVisibility,
    pub(crate) visibility_observers:
        SubscriberSet<(), Box<dyn FnMut(WindowVisibility, &mut Window, &mut App) -> bool>>,
    hovered: Rc<Cell<bool>>,
    pub(crate) needs_present: Rc<Cell<bool>>,
    /// Tracks recent input event timestamps to determine if input is arriving at a high rate.
    /// Used to selectively enable VRR optimization only when input rate exceeds 60fps.
    pub(crate) input_rate_tracker: Rc<RefCell<InputRateTracker>>,
    #[cfg(feature = "profiler")]
    pub(crate) window_profiler: profiler::WindowProfiler,
    last_input_modality: InputModality,
    touch_gestures: TouchGestureRecognizer,
    touch_prediction_enabled: bool,
    long_press_timer: Option<Task<()>>,
    long_press_capture: Option<EntityId>,
    pub(crate) refreshing: bool,
    refresh_after_focus: bool,
    pub(crate) activation_observers: SubscriberSet<(), AnyObserver>,
    pub(crate) focus: Option<FocusId>,
    focus_enabled: bool,
    /// Incremented every time focus moves. Used to invalidate a
    /// pending keyboard activation state when focus changes.
    pub(crate) focus_generation: u64,
    pending_input: Option<PendingInput>,
    pending_modifier: ModifierState,
    pub(crate) pending_input_observers: SubscriberSet<(), AnyObserver>,
    prompt: Option<RenderablePromptHandle>,
    pub(crate) client_inset: Option<Pixels>,
    /// The hitbox that has captured the pointer, if any.
    /// While captured, mouse events route to this hitbox regardless of hit testing.
    captured_hitbox: Option<HitboxId>,
    pointer_lock: Option<PointerLockState>,
    #[cfg(any(feature = "inspector", debug_assertions))]
    inspector: Option<Entity<Inspector>>,
    #[cfg(feature = "profiler")]
    debug_frame_overlay: crate::debug_overlay::DebugFrameOverlay,
    pub(crate) a11y: A11y,
}

#[derive(Clone, Debug, Default)]
struct ModifierState {
    modifiers: Modifiers,
    saw_other_input: bool,
}

/// Tracks input event timestamps to determine if input is arriving at a high rate.
/// Used for selective VRR (Variable Refresh Rate) optimization.
#[derive(Clone, Debug)]
pub(crate) struct InputRateTracker {
    timestamps: Vec<Instant>,
    window: Duration,
    inputs_per_second: u32,
    sustain_until: Instant,
    sustain_duration: Duration,
}

impl Default for InputRateTracker {
    fn default() -> Self {
        Self {
            timestamps: Vec::new(),
            window: Duration::from_millis(100),
            inputs_per_second: 60,
            sustain_until: Instant::now(),
            sustain_duration: Duration::from_secs(1),
        }
    }
}

impl InputRateTracker {
    pub fn record_input(&mut self) {
        let now = Instant::now();
        self.timestamps.push(now);
        self.prune_old_timestamps(now);

        let min_events = self.inputs_per_second as u128 * self.window.as_millis() / 1000;
        if self.timestamps.len() as u128 >= min_events {
            self.sustain_until = now + self.sustain_duration;
        }
    }

    pub fn is_high_rate(&self) -> bool {
        Instant::now() < self.sustain_until
    }

    fn prune_old_timestamps(&mut self, now: Instant) {
        self.timestamps
            .retain(|&t| now.duration_since(t) <= self.window);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DrawPhase {
    None,
    Prepaint,
    Paint,
    Focus,
}

pub(crate) const PENDING_INPUT_TIMEOUT: Duration = Duration::from_secs(1);

/// Pending input for a potential multi-stroke key binding.
pub struct PendingInputStatus<'a> {
    keystrokes: &'a [Keystroke],
    timeout: Option<PendingInputTimeoutStatus>,
}

impl<'a> PendingInputStatus<'a> {
    /// Returns the keystrokes entered so far.
    pub fn keystrokes(&self) -> &'a [Keystroke] {
        self.keystrokes
    }

    /// Returns the timeout state for flushing this input, if it needs a timeout.
    pub fn timeout(&self) -> Option<PendingInputTimeoutStatus> {
        self.timeout
    }
}

/// The timeout state for pending input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PendingInputTimeoutStatus {
    duration: Duration,
    remaining: Duration,
    started_at: Option<Instant>,
    paused: bool,
}

impl PendingInputTimeoutStatus {
    /// Returns the full timeout duration.
    pub fn duration(&self) -> Duration {
        self.duration
    }

    /// Returns the duration remaining before pending input is flushed.
    pub fn remaining(&self, cx: &App) -> Duration {
        self.started_at
            .map(|started_at| {
                self.remaining
                    .saturating_sub(cx.background_executor().now() - started_at)
            })
            .unwrap_or(self.remaining)
    }

    /// Returns whether the timeout is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }
}

#[derive(Debug)]
struct PendingInputTimeout {
    duration: Duration,
    remaining: Duration,
    state: PendingInputTimeoutState,
}

#[derive(Debug)]
enum PendingInputTimeoutState {
    Running { started_at: Instant, task: Task<()> },
    Paused { pause: PendingInputTimeoutPause },
}

#[derive(Debug)]
struct PendingInputTimeoutPause {
    owner_id: EntityId,
    _release_subscription: Subscription,
}

impl PendingInputTimeout {
    fn is_paused(&self) -> bool {
        matches!(&self.state, PendingInputTimeoutState::Paused { .. })
    }

    fn pause(&mut self, pause: PendingInputTimeoutPause, now: Instant) -> bool {
        match std::mem::replace(&mut self.state, PendingInputTimeoutState::Paused { pause }) {
            PendingInputTimeoutState::Running { started_at, task } => {
                self.remaining = self.remaining.saturating_sub(now - started_at);
                drop(task);
                true
            }
            previous_state @ PendingInputTimeoutState::Paused { .. } => {
                self.state = previous_state;
                false
            }
        }
    }

    fn pause_owner_id(&self) -> Option<EntityId> {
        match &self.state {
            PendingInputTimeoutState::Running { .. } => None,
            PendingInputTimeoutState::Paused { pause } => Some(pause.owner_id),
        }
    }

    fn resume(&mut self, owner_id: EntityId, started_at: Instant, task: Task<()>) -> bool {
        match std::mem::replace(
            &mut self.state,
            PendingInputTimeoutState::Running { started_at, task },
        ) {
            PendingInputTimeoutState::Paused { pause } if pause.owner_id == owner_id => true,
            previous_state => {
                self.state = previous_state;
                false
            }
        }
    }

    fn reset_duration(&mut self, duration: Duration) {
        self.duration = duration;
        self.remaining = duration;
    }

    fn status(&self) -> PendingInputTimeoutStatus {
        let (started_at, paused) = match &self.state {
            PendingInputTimeoutState::Running { started_at, .. } => (Some(*started_at), false),
            PendingInputTimeoutState::Paused { .. } => (None, true),
        };
        PendingInputTimeoutStatus {
            duration: self.duration,
            remaining: self.remaining,
            started_at,
            paused,
        }
    }
}

/// The origin of the action currently being dispatched in this window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionInvocation {
    /// The initial press of a physical key or a replay of that press.
    KeyPress,
    /// A held key repeating, including a replay of that repeat.
    KeyRepeat,
    /// An action dispatched explicitly by application code.
    Programmatic,
}
impl ActionInvocation {
    fn from_key(is_held: bool) -> Self {
        if is_held {
            Self::KeyRepeat
        } else {
            Self::KeyPress
        }
    }
}

#[derive(Default, Debug)]
struct PendingInput {
    keystrokes: SmallVec<[Keystroke; 1]>,
    held: SmallVec<[bool; 1]>,
    focus: Option<FocusId>,
    timeout: Option<PendingInputTimeout>,
}

pub(crate) struct ElementStateBox {
    pub(crate) inner: Box<dyn Any>,
    #[cfg(debug_assertions)]
    pub(crate) type_name: &'static str,
}

fn default_bounds(display_id: Option<DisplayId>, cx: &mut App) -> WindowBounds {
    // TODO, BUG: if you open a window with the currently active window
    // on the stack, this will erroneously fallback to `None`
    //
    // TODO these should be the initial window bounds not considering maximized/fullscreen
    let active_window_bounds = cx
        .active_window()
        .and_then(|w| w.update(cx, |_, window, _| window.window_bounds()).ok());

    const CASCADE_OFFSET: f32 = 25.0;

    let display = display_id
        .map(|id| cx.find_display(id))
        .unwrap_or_else(|| cx.primary_display());

    let default_placement = || Bounds::new(point(px(0.), px(0.)), DEFAULT_WINDOW_SIZE);

    // Use visible_bounds to exclude taskbar/dock areas
    let display_bounds = display
        .as_ref()
        .map(|d| d.visible_bounds())
        .unwrap_or_else(default_placement);

    let (
        Bounds {
            origin: base_origin,
            size: base_size,
        },
        window_bounds_ctor,
    ): (_, fn(Bounds<Pixels>) -> WindowBounds) = match active_window_bounds {
        Some(bounds) => match bounds {
            WindowBounds::Windowed(bounds) => (bounds, WindowBounds::Windowed),
            WindowBounds::Maximized(bounds) => (bounds, WindowBounds::Maximized),
            WindowBounds::Fullscreen(bounds) => (bounds, WindowBounds::Fullscreen),
        },
        None => (
            display
                .as_ref()
                .map(|d| d.default_bounds())
                .unwrap_or_else(default_placement),
            WindowBounds::Windowed,
        ),
    };

    let cascade_offset = point(px(CASCADE_OFFSET), px(CASCADE_OFFSET));
    let proposed_origin = base_origin + cascade_offset;
    let proposed_bounds = Bounds::new(proposed_origin, base_size);

    let display_right = display_bounds.origin.x + display_bounds.size.width;
    let display_bottom = display_bounds.origin.y + display_bounds.size.height;
    let window_right = proposed_bounds.origin.x + proposed_bounds.size.width;
    let window_bottom = proposed_bounds.origin.y + proposed_bounds.size.height;

    let fits_horizontally = window_right <= display_right;
    let fits_vertically = window_bottom <= display_bottom;

    let final_origin = match (fits_horizontally, fits_vertically) {
        (true, true) => proposed_origin,
        (false, true) => point(display_bounds.origin.x, base_origin.y),
        (true, false) => point(base_origin.x, display_bounds.origin.y),
        (false, false) => display_bounds.origin,
    };
    window_bounds_ctor(Bounds::new(final_origin, base_size))
}

impl Window {
    pub(crate) fn new(
        handle: AnyWindowHandle,
        options: WindowOptions,
        cx: &mut App,
    ) -> Result<Self> {
        let WindowOptions {
            window_bounds,
            titlebar,
            focus,
            show,
            kind,
            is_movable,
            app_owns_titlebar_drag,
            inactive_frame_interval,
            is_resizable,
            is_minimizable,
            display_id,
            window_background,
            app_id,
            window_min_size,
            window_decorations,
            #[cfg_attr(
                not(any(target_os = "linux", target_os = "freebsd")),
                allow(unused_variables)
            )]
            icon,
            #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
            tabbing_identifier,
            #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
            use_display_p3,
        } = options;

        let initial_window_title = titlebar
            .as_ref()
            .and_then(|titlebar| titlebar.title.clone());

        let window_bounds = window_bounds.unwrap_or_else(|| default_bounds(display_id, cx));
        let mut platform_window = cx.platform.open_window(
            handle,
            WindowParams {
                bounds: window_bounds.get_bounds(),
                titlebar,
                kind,
                is_movable,
                app_owns_titlebar_drag,
                is_resizable,
                is_minimizable,
                focus,
                show,
                display_id,
                window_min_size,
                app_id: app_id.clone(),
                icon,
                #[cfg(target_os = "macos")]
                tabbing_identifier,
                #[cfg(target_os = "macos")]
                use_display_p3,
            },
        )?;

        let tab_bar_visible = platform_window.tab_bar_visible();
        SystemWindowTabController::init_visible(cx, tab_bar_visible);
        if let Some(tabs) = platform_window.tabbed_windows() {
            SystemWindowTabController::add_tab(cx, handle.window_id(), tabs);
        }

        let display_id = platform_window.display().map(|display| display.id());
        let sprite_atlas = platform_window.sprite_atlas();
        let mouse_position = platform_window.mouse_position();
        let modifiers = platform_window.modifiers();
        let capslock = platform_window.capslock();
        let content_size = platform_window.content_size();
        let scale_factor = platform_window.scale_factor();
        let appearance = platform_window.appearance();
        let text_system = Arc::new(WindowTextSystem::new(cx.text_system().clone()));
        let invalidator = WindowInvalidator::new(handle.window_id());
        let active = Rc::new(Cell::new(platform_window.is_active()));
        let visibility = platform_window.visibility();
        #[cfg(feature = "profiler")]
        profiler::journal::record_window_visibility(handle.window_id(), visibility);
        let hovered = Rc::new(Cell::new(platform_window.is_hovered()));
        let needs_present = Rc::new(Cell::new(false));
        let next_frame_callbacks: Rc<RefCell<Vec<FrameCallback>>> = Default::default();
        let input_rate_tracker = Rc::new(RefCell::new(InputRateTracker::default()));
        let last_frame_time = Rc::new(Cell::new(None));

        platform_window
            .request_decorations(window_decorations.unwrap_or(WindowDecorations::Server));
        platform_window.set_background_appearance(window_background);

        match window_bounds {
            WindowBounds::Fullscreen(_) => platform_window.toggle_fullscreen(),
            WindowBounds::Maximized(_) => platform_window.zoom(),
            WindowBounds::Windowed(_) => {}
        }

        let accessibility_force_disabled = cx.accessibility_force_disabled;
        let a11y_active_flag = Arc::new(AtomicBool::new(false));

        #[cfg(not(target_family = "wasm"))]
        if !accessibility_force_disabled {
            let mut initial_root_node = accesskit::Node::new(accesskit::Role::Window);
            if let Some(title) = &initial_window_title {
                initial_root_node.set_label(title.to_string());
            }
            let initial_tree = accesskit::TreeUpdate {
                nodes: vec![(ROOT_NODE_ID, initial_root_node)],
                tree: Some(accesskit::Tree::new(ROOT_NODE_ID)),
                tree_id: accesskit::TreeId::ROOT,
                focus: ROOT_NODE_ID,
            };
            let (activation_sender, activation_receiver) = async_channel::unbounded::<()>();
            let (deactivation_sender, deactivation_receiver) = async_channel::unbounded::<()>();
            let (action_sender, action_receiver) =
                async_channel::unbounded::<accesskit::ActionRequest>();

            platform_window.a11y_init(crate::A11yCallbacks {
                activation: {
                    let active_flag = a11y_active_flag.clone();
                    Box::new(move || {
                        log::info!("Accessibility activated");
                        active_flag.store(true, SeqCst);
                        activation_sender.send_blocking(()).log_err();
                        Some(initial_tree.clone())
                    })
                },
                action: Box::new(move |request| {
                    action_sender.send_blocking(request).log_err();
                }),
                deactivation: {
                    let active_flag = a11y_active_flag.clone();
                    Box::new(move || {
                        log::info!("Accessibility deactivated");
                        active_flag.store(false, SeqCst);
                        deactivation_sender.send_blocking(()).log_err();
                    })
                },
            });

            // A11y can be activated at any time, and so we cannot compute a
            // correct `TreeUpdate` on-demand. When this happens, we return a
            // default empty `TreeUpdate`.
            //
            // So we force a new frame, which will then send a correct `TreeUpdate`.
            let mut async_cx = cx.to_async();
            cx.foreground_executor()
                .spawn(async move {
                    while activation_receiver.recv().await.is_ok() {
                        handle
                            .update(&mut async_cx, |_, window, _| window.refresh())
                            .log_err();
                    }
                })
                .detach();

            let mut async_cx = cx.to_async();
            cx.foreground_executor()
                .spawn(async move {
                    while deactivation_receiver.recv().await.is_ok() {
                        handle
                            .update(&mut async_cx, |_, window, _| window.refresh())
                            .log_err();
                    }
                })
                .detach();

            let mut async_cx = cx.to_async();
            cx.foreground_executor()
                .spawn(async move {
                    while let Ok(request) = action_receiver.recv().await {
                        handle
                            .update(&mut async_cx, |_, window, cx| {
                                window.handle_a11y_action(request, cx);
                            })
                            .log_err();
                    }
                })
                .detach();
        }

        platform_window.on_close(Box::new({
            let window_id = handle.window_id();
            let mut cx = cx.to_async();
            move || {
                let _ = handle.update(&mut cx, |_, window, _| window.remove_window());
                let _ = cx.update(|cx| {
                    SystemWindowTabController::remove_tab(cx, window_id);
                });
            }
        }));
        platform_window.on_request_frame(Box::new({
            let mut cx = cx.to_async();
            let invalidator = invalidator.clone();
            let active = active.clone();
            let needs_present = needs_present.clone();
            let next_frame_callbacks = next_frame_callbacks.clone();
            let input_rate_tracker = input_rate_tracker.clone();
            let mut deferred_force_render = false;
            move |request_frame_options| {
                #[cfg(feature = "profiler")]
                let (_foreground_turn, window_id) = {
                    let foreground_turn = profiler::journal::foreground_turn();
                    let window_id = handle.window_id();
                    profiler::journal::record_platform_signal(profiler::journal::PlatformSignal {
                        window_id,
                        signal_at: request_frame_options.signal_at,
                        handled_at: Instant::now(),
                        source: request_frame_options.signal_source,
                    });
                    (foreground_turn, window_id)
                };
                // This must be checked before accessing App: if this request
                // arrived re-entrantly while a draw is on this thread's stack
                // (e.g. via a nested message pump in the Windows window
                // procedure), drawing would nest draws, and even touching the
                // App would panic on its already-mutable borrow. Skip instead;
                // the platform leaves the window invalidated (or re-invalidates
                // it), so a fresh request arrives once the in-progress draw
                // unwinds. Remember force_render so the deferred frame still
                // bypasses the view cache.
                //
                // Returning here skips `complete_frame`, which on Wayland would
                // stall the window's frame callbacks (no `surface.commit()`) —
                // but calling it would hit the App borrow panic above, and this
                // branch is unreachable there in practice: only Windows pumps
                // platform events (and thus requests frames) mid-draw.
                if draw_in_progress() {
                    log::debug!("deferring re-entrant window draw request");
                    deferred_force_render |= request_frame_options.force_render;
                    #[cfg(feature = "profiler")]
                    profiler::journal::record_reentrant_frame_skipped(window_id, Instant::now());
                    return;
                }
                // Take the deferred flag first: `||` short-circuits, and leaving
                // the flag set when this request already forces a render would
                // force a second, redundant render on the next frame.
                let force_render =
                    mem::take(&mut deferred_force_render) || request_frame_options.force_render;

                let thermal_state = handle
                    .update(&mut cx, |_, _, cx| cx.thermal_state())
                    .log_err();

                // Throttle frame rate based on conditions:
                // - Thermal pressure (Serious/Critical): cap to ~60fps
                // - Inactive window (not focused): cap to ~30fps to save energy
                let min_frame_interval = if request_frame_options.require_presentation
                    || (!request_frame_options.force_render
                        && next_frame_callbacks.borrow().is_empty())
                {
                    None
                } else if !active.get() && !input_rate_tracker.borrow_mut().is_high_rate() {
                    inactive_frame_interval.map(|interval| (interval, FrameRateLimit::Inactive))
                } else if let Some(ThermalState::Critical | ThermalState::Serious) = thermal_state {
                    Some((Duration::from_micros(16667), FrameRateLimit::Thermal))
                } else {
                    None
                };

                let now = Instant::now();
                #[cfg_attr(not(feature = "profiler"), expect(unused_variables))]
                if let Some((min_interval, limit)) = min_frame_interval {
                    if let Some(last_frame) = last_frame_time.get()
                        && now.duration_since(last_frame) < min_interval
                    {
                        // Don't lose a pending forced render to throttling.
                        deferred_force_render |= force_render;
                        // Deferred by throttling: ask demand-driven platforms to retry.
                        handle
                            .update(&mut cx, |_, window, _| {
                                window.platform_window.schedule_frame();
                            })
                            .log_err();
                        // The demand that entered this branch (a deferred forced
                        // render or pending next-frame callbacks) is still
                        // unserved; platforms that stop requesting frames for
                        // idle windows need a wakeup to deliver the retry.
                        invalidator.wake_platform();
                        #[cfg(feature = "profiler")]
                        profiler::journal::record_frame_skipped(
                            window_id,
                            Instant::now(),
                            match limit {
                                FrameRateLimit::Inactive => {
                                    profiler::journal::FrameSkipReason::InactiveFrameRateLimit
                                }
                                FrameRateLimit::Thermal => {
                                    profiler::journal::FrameSkipReason::ThermalFrameRateLimit
                                }
                            },
                        );
                        return;
                    }
                }
                last_frame_time.set(Some(now));

                let pending_next_frame_callbacks = next_frame_callbacks.take();
                if !pending_next_frame_callbacks.is_empty() {
                    handle
                        .update(&mut cx, |_, window, cx| {
                            for callback in pending_next_frame_callbacks {
                                callback(window, cx);
                            }
                        })
                        .log_err();
                }

                // Keep presenting if input was recently arriving at a high rate (>= 60fps).
                // Once high-rate input is detected, we sustain presentation for 1 second
                // to prevent display underclocking during active input.
                let needs_present = request_frame_options.require_presentation
                    || needs_present.get()
                    || input_rate_tracker.borrow_mut().is_high_rate();

                let should_draw = invalidator.is_dirty() || force_render;
                if should_draw {
                    measure("frame duration", || {
                        handle
                            .update(&mut cx, |_, window, cx| {
                                #[cfg(feature = "profiler")]
                                window
                                    .window_profiler
                                    .record_frame_signal(request_frame_options.signal_at);
                                if force_render {
                                    // Bypass cached view reuse so we don't replay stale
                                    // atlas tile references after a GPU device recovery.
                                    window.refresh();
                                }
                                let arena_clear_needed = window.draw(cx);
                                window.present();
                                arena_clear_needed.clear(cx);
                            })
                            .log_err();
                    })
                } else if needs_present {
                    handle
                        .update(&mut cx, |_, window, _| window.present())
                        .log_err();
                }

                handle
                    .update(&mut cx, |_, window, _| {
                        if window.invalidator.is_dirty()
                            || !window.next_frame_callbacks.borrow().is_empty()
                        {
                            window.platform_window.schedule_frame();
                        }
                    })
                    .log_err();

                // Platforms that stop requesting frames for idle windows only
                // deliver another request after a wakeup. If demand remains
                // after this frame (the window was re-invalidated mid-draw, or
                // animations scheduled next-frame callbacks), re-arm the frame
                // source explicitly.
                if invalidator.is_dirty() || !next_frame_callbacks.borrow().is_empty() {
                    invalidator.wake_platform();
                }
                #[cfg(feature = "profiler")]
                if !should_draw {
                    profiler::journal::record_frame_skipped(
                        window_id,
                        Instant::now(),
                        profiler::journal::FrameSkipReason::NoRenderNeeded,
                    );
                }
            }
        }));
        invalidator.set_platform_waker(platform_window.frame_waker());
        platform_window.on_visual_viewport_changed(Box::new({
            let mut cx = cx.to_async();
            move || {
                handle
                    .update(&mut cx, |_, window, _| window.refresh())
                    .log_err();
            }
        }));
        platform_window.on_insets_changed(Box::new({
            let mut cx = cx.to_async();
            move |_| {
                handle
                    .update(&mut cx, |_, window, _| window.refresh())
                    .log_err();
            }
        }));
        platform_window.on_resize(Box::new({
            let mut cx = cx.to_async();
            move |_, _| {
                handle
                    .update(&mut cx, |_, window, cx| window.bounds_changed(cx))
                    .log_err();
            }
        }));
        platform_window.on_moved(Box::new({
            let mut cx = cx.to_async();
            move || {
                handle
                    .update(&mut cx, |_, window, cx| window.bounds_changed(cx))
                    .log_err();
            }
        }));
        platform_window.on_display_changed(Box::new({
            let cx = cx.to_async();
            move || cx.update(|cx| Window::display_changed(handle, cx))
        }));
        platform_window.on_appearance_changed(Box::new({
            let cx = cx.to_async();
            let foreground_executor = cx.foreground_executor().clone();
            move || {
                let mut cx = cx.clone();
                // Defer the update because changing the AppKit appearance may
                // synchronously invoke this callback while App is already borrowed.
                foreground_executor
                    .spawn(async move {
                        handle
                            .update(&mut cx, |_, window, cx| window.appearance_changed(cx))
                            .log_err();
                    })
                    .detach();
            }
        }));
        platform_window.on_button_layout_changed(Box::new({
            let mut cx = cx.to_async();
            move || {
                handle
                    .update(&mut cx, |_, window, cx| window.button_layout_changed(cx))
                    .log_err();
            }
        }));
        platform_window.on_active_status_change(Box::new({
            let mut cx = cx.to_async();
            move |active| {
                handle
                    .update(&mut cx, |_, window, cx| {
                        window.active.set(active);
                        if !active { window.cancel_pointer_lock(); }
                        window.modifiers = window.platform_window.modifiers();
                        window.capslock = window.platform_window.capslock();
                        window
                            .activation_observers
                            .clone()
                            .retain(&(), |callback| callback(window, cx));

                        window.bounds_changed(cx);
                        window.refresh();

                        SystemWindowTabController::update_last_active(cx, window.handle.id);
                    })
                    .log_err();
            }
        }));
        platform_window.on_visibility_change(Box::new({
            let mut cx = cx.to_async();
            move |_| {
                handle
                    .update(&mut cx, |_, window, cx| {
                        window.refresh_visibility(cx);
                    })
                    .log_err();
            }
        }));
        platform_window.on_hover_status_change(Box::new({
            let mut cx = cx.to_async();
            move |active| {
                handle
                    .update(&mut cx, |_, window, _| {
                        window.hovered.set(active);
                        window.refresh();
                    })
                    .log_err();
            }
        }));
        platform_window.on_input({
            let mut cx = cx.to_async();
            Box::new(move |event| {
                handle
                    .update(&mut cx, |_, window, cx| window.dispatch_event(event, cx))
                    .log_err()
                    .unwrap_or(DispatchEventResult::default())
            })
        });
        platform_window.on_hit_test_window_control({
            let mut cx = cx.to_async();
            Box::new(move || {
                handle
                    .update(&mut cx, |_, window, _cx| {
                        for (area, hitbox) in &window.rendered_frame.window_control_hitboxes {
                            if window.mouse_hit_test.ids.contains(&hitbox.id) {
                                return Some(*area);
                            }
                        }
                        None
                    })
                    .log_err()
                    .unwrap_or(None)
            })
        });
        platform_window.on_move_tab_to_new_window({
            let mut cx = cx.to_async();
            Box::new(move || {
                handle
                    .update(&mut cx, |_, _window, cx| {
                        SystemWindowTabController::move_tab_to_new_window(cx, handle.window_id());
                    })
                    .log_err();
            })
        });
        platform_window.on_merge_all_windows({
            let mut cx = cx.to_async();
            Box::new(move || {
                handle
                    .update(&mut cx, |_, _window, cx| {
                        SystemWindowTabController::merge_all_windows(cx, handle.window_id());
                    })
                    .log_err();
            })
        });
        platform_window.on_select_next_tab({
            let mut cx = cx.to_async();
            Box::new(move || {
                handle
                    .update(&mut cx, |_, _window, cx| {
                        SystemWindowTabController::select_next_tab(cx, handle.window_id());
                    })
                    .log_err();
            })
        });
        platform_window.on_select_previous_tab({
            let mut cx = cx.to_async();
            Box::new(move || {
                handle
                    .update(&mut cx, |_, _window, cx| {
                        SystemWindowTabController::select_previous_tab(cx, handle.window_id())
                    })
                    .log_err();
            })
        });
        platform_window.on_toggle_tab_bar({
            let mut cx = cx.to_async();
            Box::new(move || {
                handle
                    .update(&mut cx, |_, window, cx| {
                        let tab_bar_visible = window.platform_window.tab_bar_visible();
                        SystemWindowTabController::set_visible(cx, tab_bar_visible);
                    })
                    .log_err();
            })
        });

        if let Some(app_id) = app_id {
            platform_window.set_app_id(&app_id);
        }

        platform_window.map_window().unwrap();

        Ok(Window {
            handle,
            invalidator,
            removed: false,
            platform_window,
            composition: Rc::new(RefCell::new(WindowCompositionState::new()?)),
            display_id,
            display_observers: SubscriberSet::new(),
            is_resizable,
            is_minimizable,
            sprite_atlas,
            text_system,
            text_rendering_mode: cx.text_rendering_mode.clone(),
            rem_size: px(16.),
            rem_size_override_stack: SmallVec::new(),
            viewport_size: content_size,
            layout_engine: Some(TaffyLayoutEngine::new()),
            root: None,
            element_id_stack: ElementIdStack::default(),
            text_style_stack: Vec::new(),
            element_contexts: ElementContextSnapshot::default(),
            a11y_owners: A11yOwnerSnapshot::default(),
            owned_states: FxHashMap::default(),
            rendered_entity_stack: Vec::new(),
            element_offset_stack: Vec::new(),
            content_mask_stack: Vec::new(),
            rounded_content_masks: Vec::new(),
            element_scale: crate::scene::ElementScale::IDENTITY,
            inert_content_depth: 0,
            pointer_events_disabled_depth: 0,
            element_opacity: 1.0,
            requested_autoscroll: None,
            last_text_input_configuration: None,
            focused_text_input: None,
            action_invocation: None,
            rendered_frame: Frame::new(DispatchTree::new(cx.keymap.clone(), cx.actions.clone())),
            next_frame: Frame::new(DispatchTree::new(cx.keymap.clone(), cx.actions.clone())),
            next_paint_scope: 1,
            next_frame_callbacks,
            next_hitbox_id: HitboxId(0),
            next_tooltip_id: TooltipId::default(),
            tooltip_bounds: None,
            dirty_views: FxHashSet::default(),
            focus_listeners: SubscriberSet::new(),
            focus_lost_listeners: SubscriberSet::new(),
            focus_lost_path: SmallVec::new(),
            default_prevented: true,
            scroll_gesture_owner: None,
            mouse_position,
            mouse_hit_test: HitTest::default(),
            modifiers,
            capslock,
            scale_factor,
            bounds_observers: SubscriberSet::new(),
            appearance,
            appearance_observers: SubscriberSet::new(),
            button_layout_observers: SubscriberSet::new(),
            active,
            visibility,
            visibility_observers: SubscriberSet::new(),
            hovered,
            needs_present,
            input_rate_tracker,
            #[cfg(feature = "profiler")]
            window_profiler: profiler::WindowProfiler::new(handle.window_id())?,
            last_input_modality: InputModality::Mouse,
            touch_gestures: TouchGestureRecognizer::new(
                cx.platform
                    .gestures()
                    .map_or_else(GestureTuning::default, |gestures| gestures.tuning()),
            ),
            touch_prediction_enabled: true,
            long_press_timer: None,
            long_press_capture: None,
            refreshing: false,
            refresh_after_focus: false,
            activation_observers: SubscriberSet::new(),
            focus: None,
            focus_enabled: true,
            focus_generation: 0,
            pending_input: None,
            pending_modifier: ModifierState::default(),
            pending_input_observers: SubscriberSet::new(),
            prompt: None,
            client_inset: None,
            image_cache_stack: Vec::new(),
            captured_hitbox: None,
            pointer_lock: None,
            #[cfg(any(feature = "inspector", debug_assertions))]
            inspector: None,
            #[cfg(feature = "profiler")]
            debug_frame_overlay: crate::debug_overlay::DebugFrameOverlay::new(),
            a11y: A11y::new(
                a11y_active_flag,
                accessibility_force_disabled,
                initial_window_title,
            ),
        })
    }

    pub(crate) fn new_focus_listener(
        &self,
        value: AnyWindowFocusListener,
    ) -> (Subscription, impl FnOnce() + use<>) {
        self.focus_listeners.insert((), value)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[expect(missing_docs)]
pub struct DispatchEventResult {
    pub propagate: bool,
    pub default_prevented: bool,
}

/// Indicates which region of the window is visible. Content falling outside of this mask will not be
/// rendered. Currently, only rectangular content masks are supported, but we give the mask its own type
/// to leave room to support more complex shapes in the future.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct ContentMask<P: Clone + Debug + Default + PartialEq> {
    /// The bounds
    pub bounds: Bounds<P>,
}

impl ContentMask<Pixels> {
    /// Scale the content mask's pixel units by the given scaling factor.
    pub fn scale(&self, factor: f32) -> ContentMask<ScaledPixels> {
        ContentMask {
            bounds: self.bounds.scale(factor),
        }
    }

    /// Intersect the content mask with the given content mask.
    pub fn intersect(&self, other: &Self) -> Self {
        let bounds = self.bounds.intersect(&other.bounds);
        ContentMask { bounds }
    }
}

impl Window {
    fn mark_view_dirty(&mut self, view_id: EntityId) {
        // Mark ancestor views as dirty. If already in the `dirty_views` set, then all its ancestors
        // should already be dirty.
        for view_id in self
            .rendered_frame
            .dispatch_tree
            .view_path_reversed(view_id)
        {
            if !self.dirty_views.insert(view_id) {
                break;
            }
        }
    }

    pub(crate) fn refresh_visibility(&mut self, cx: &mut App) {
        let visibility = self.platform_window.visibility();
        if self.visibility != visibility {
            self.visibility = visibility;
            #[cfg(feature = "profiler")]
            profiler::journal::record_window_visibility(self.handle.window_id(), visibility);
            self.visibility_observers
                .clone()
                .retain(&(), |callback| callback(visibility, self, cx));
        }
        #[cfg(feature = "profiler")]
        if self.invalidator.is_dirty() || self.needs_present.get() {
            profiler::journal::record_frame_pending(self.handle.window_id(), Instant::now());
        }
    }

    /// Whether the platform is presenting this window's frames (see
    /// [`WindowVisibility`]).
    pub fn visibility(&self) -> WindowVisibility {
        self.visibility
    }

    /// Whether frames drawn for this window will be shown.
    ///
    /// This is not the window's shown/hidden state: a shown window that is
    /// fully behind another window, minimized, or on a sleeping display is not
    /// visible here.
    pub fn is_visible(&self) -> bool {
        self.visibility.is_visible()
    }

    /// Registers a callback to be invoked when the window's visibility changes.
    pub fn observe_window_visibility(
        &self,
        mut callback: impl FnMut(WindowVisibility, &mut Window, &mut App) + 'static,
    ) -> Subscription {
        let (subscription, activate) = self.visibility_observers.insert(
            (),
            Box::new(move |visibility, window, cx| {
                callback(visibility, window, cx);
                true
            }),
        );
        activate();
        subscription
    }

    /// Registers a callback to be invoked when the window appearance changes.
    pub fn observe_window_appearance(
        &self,
        mut callback: impl FnMut(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let (subscription, activate) = self.appearance_observers.insert(
            (),
            Box::new(move |window, cx| {
                callback(window, cx);
                true
            }),
        );
        activate();
        subscription
    }

    /// Registers a callback to be invoked when the window button layout changes.
    pub fn observe_button_layout_changed(
        &self,
        mut callback: impl FnMut(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let (subscription, activate) = self.button_layout_observers.insert(
            (),
            Box::new(move |window, cx| {
                callback(window, cx);
                true
            }),
        );
        activate();
        subscription
    }

    /// Replaces the root entity of the window with a new one.
    pub fn replace_root<E>(
        &mut self,
        cx: &mut App,
        build_view: impl FnOnce(&mut Window, &mut Context<E>) -> E,
    ) -> Entity<E>
    where
        E: 'static + Render,
    {
        let view = cx.new(|cx| build_view(self, cx));
        self.root = Some(view.clone().into());
        self.refresh();
        view
    }

    /// Returns the root entity of the window, if it has one.
    pub fn root<E>(&self) -> Option<Option<Entity<E>>>
    where
        E: 'static + Render,
    {
        self.root
            .as_ref()
            .map(|view| view.clone().downcast::<E>().ok())
    }

    /// Obtain a handle to the window that belongs to this context.
    pub fn window_handle(&self) -> AnyWindowHandle {
        self.handle
    }

    /// Enables native window composition and returns its controller.
    ///
    /// GPUI's root scene is rendered below surfaces created by the controller,
    /// while deferred and window-level overlays are rendered above them.
    pub fn enable_window_composition(&self) -> anyhow::Result<WindowComposition<'_>> {
        self.platform_window.enable_window_composition()?;
        let composition = WindowComposition {
            platform_window: self.platform_window.as_ref(),
            state: self.composition.clone(),
        };
        composition.synchronize_platform_order()?;
        Ok(composition)
    }

    /// Paints a scope of scene operations onto a GPUI surface in this window's
    /// composition tree, then restores the previous surface.
    pub fn with_composition_surface<R>(
        &mut self,
        surface: crate::CompositionSurfaceId,
        paint: impl FnOnce(&mut Self) -> R,
    ) -> anyhow::Result<R> {
        self.invalidator.debug_assert_paint();
        anyhow::ensure!(
            self.composition.borrow().tree.kind(surface)? == crate::CompositionSurfaceKind::Gpui,
            "paint operations can only target GPUI composition surfaces"
        );
        let previous_surface = self
            .next_frame
            .composition_surface_starts
            .last()
            .map(|(surface, _)| *surface)
            .context("composition paint scope has no base surface")?;
        self.set_composition_surface(surface);
        let result = paint(self);
        self.set_composition_surface(previous_surface);
        Ok(result)
    }

    fn set_composition_surface(&mut self, surface: crate::CompositionSurfaceId) {
        if self
            .next_frame
            .composition_surface_starts
            .last()
            .is_some_and(|(current, _)| *current == surface)
        {
            return;
        }
        self.next_frame
            .composition_surface_starts
            .push((surface, self.next_frame.scene.len()));
    }

    /// Mark the window as dirty, scheduling it to be redrawn on the next frame.
    pub fn refresh(&mut self) {
        if self.invalidator.inner.borrow().draw_phase == DrawPhase::Focus {
            self.refresh_after_focus = true;
        } else if self.invalidator.not_drawing() {
            self.refreshing = true;
            self.invalidator.set_dirty(true);
        }
    }

    /// Close this window.
    pub fn remove_window(&mut self) {
        self.removed = true;
    }

    /// Obtain the currently focused [`FocusHandle`]. If no elements are focused, returns `None`.
    pub fn focused(&self, cx: &App) -> Option<FocusHandle> {
        self.focus
            .and_then(|id| FocusHandle::for_id(id, &cx.focus_handles))
    }

    /// Returns the number of accepted focus changes for regression tests.
    /// Unlike focus-event listeners, this also observes intermediate changes
    /// made before the next frame dispatches its final focus path.
    #[cfg(any(test, feature = "test-support"))]
    pub fn debug_focus_generation(&self) -> u64 {
        self.focus_generation
    }

    /// While focus-lost listeners are being dispatched, returns the closest ancestor of the
    /// previously focused element that can still receive focus, making it a suitable target
    /// for focus restoration. Returns `None` at all other times, or when no such ancestor exists.
    pub fn focus_lost_restore_target(&self, cx: &App) -> Option<FocusHandle> {
        let (_leaf, ancestors) = self.focus_lost_path.split_last()?;
        ancestors.iter().rev().find_map(|id| {
            self.rendered_frame.dispatch_tree.focusable_node_id(*id)?;
            FocusHandle::for_id(*id, &cx.focus_handles)
        })
    }

    /// Returns the earliest currently registered handle in the window's focus
    /// order. Unmounted handles are excluded; no focus events are dispatched.
    pub fn first_in_focus_order(&self, handles: &[FocusHandle]) -> Option<FocusHandle> {
        self.rendered_frame.tab_stops.first_registered(handles)
    }

    /// Returns the first mounted tab stop strictly inside `parent` in rendered
    /// focus order. The parent itself and non-tab stops are excluded. This does
    /// not move focus or dispatch focus events.
    pub fn first_tabbable_within(&self, parent: &FocusHandle) -> Option<FocusHandle> {
        self.rendered_frame
            .tab_stops
            .first_tabbable_matching(|handle| {
                handle.id != parent.id && parent.contains(handle, self)
            })
    }

    /// Returns the next mounted tab stop using the same wraparound order as
    /// [`Window::focus_next`], without changing focus.
    pub fn next_tabbable(&self, current: &FocusHandle) -> Option<FocusHandle> {
        self.rendered_frame.tab_stops.next(Some(&current.id))
    }

    /// Returns the previous mounted tab stop using the same wraparound order as
    /// [`Window::focus_prev`], without changing focus.
    pub fn previous_tabbable(&self, current: &FocusHandle) -> Option<FocusHandle> {
        self.rendered_frame.tab_stops.prev(Some(&current.id))
    }

    // Drawing already schedules focus movement after its listeners finish and
    // excludes restoration to handles outside the rendered tree.
    fn refresh_for_focus_change(&mut self) {
        if self.invalidator.not_drawing() {
            self.refresh();
        }
    }

    /// Move focus to the element associated with the given [`FocusHandle`].
    pub fn focus(&mut self, handle: &FocusHandle, cx: &mut App) {
        if !self.focus_enabled || self.focus == Some(handle.id) {
            return;
        }

        self.cancel_pointer_lock();
        self.focus = Some(handle.id);
        self.focus_generation = self.focus_generation.wrapping_add(1);
        self.clear_pending_keystrokes(cx);

        self.refresh_for_focus_change();
    }

    /// Remove focus from all elements within this context's window.
    pub fn blur(&mut self, cx: &mut App) {
        self.cancel_pointer_lock();
        self.clear_pending_keystrokes(cx);

        if !self.focus_enabled {
            return;
        }

        if self.focus.is_some() {
            self.focus_generation = self.focus_generation.wrapping_add(1);
        }
        self.focus = None;
        self.refresh_for_focus_change();
    }

    /// Blur the window and don't allow anything in it to be focused again.
    pub fn disable_focus(&mut self, cx: &mut App) {
        self.blur(cx);
        self.focus_enabled = false;
    }

    /// Move focus to next tab stop.
    pub fn focus_next(&mut self, cx: &mut App) {
        if !self.focus_enabled {
            return;
        }

        if let Some(handle) = self.rendered_frame.tab_stops.next(self.focus.as_ref()) {
            self.focus(&handle, cx)
        }
    }

    /// Move focus to previous tab stop.
    pub fn focus_prev(&mut self, cx: &mut App) {
        if !self.focus_enabled {
            return;
        }

        if let Some(handle) = self.rendered_frame.tab_stops.prev(self.focus.as_ref()) {
            self.focus(&handle, cx)
        }
    }

    /// Accessor for the text system.
    pub fn text_system(&self) -> &Arc<WindowTextSystem> {
        &self.text_system
    }

    /// The current text style. Which is composed of all the style refinements provided to `with_text_style`.
    pub fn text_style(&self) -> TextStyle {
        let mut style = TextStyle::default();
        for refinement in &self.text_style_stack {
            style.refine(refinement);
        }
        style
    }

    /// Check if the platform window is maximized.
    ///
    /// On some platforms (namely Windows) this is different than the bounds being the size of the display
    pub fn is_maximized(&self) -> bool {
        self.platform_window.is_maximized()
    }

    /// request a certain window decoration (Wayland)
    pub fn request_decorations(&self, decorations: WindowDecorations) {
        self.platform_window.request_decorations(decorations);
    }

    /// Set the exclusive zone for a layer-shell surface: how much screen space it
    /// reserves so other surfaces avoid occluding it (e.g. a panel reserving space).
    /// Positive values reserve that distance from the anchored edge, 0 lets the
    /// surface be moved out of others' exclusive zones, and -1 ignores reserved
    /// space and may extend under other surfaces. (Wayland layer-shell windows only)
    pub fn set_exclusive_zone(&self, zone: Pixels) {
        self.platform_window.set_exclusive_zone(zone);
    }

    /// Set which anchored edge a layer-shell surface's exclusive zone applies to.
    /// This is only needed to disambiguate a corner-anchored surface; otherwise the
    /// edge is deduced from the anchor. The edge must be a single edge the surface
    /// is anchored to, or it is ignored. (Wayland layer-shell windows only)
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    pub fn set_exclusive_edge(&self, edge: crate::layer_shell::Anchor) {
        self.platform_window.set_exclusive_edge(edge);
    }

    /// Start an interactive window resize operation if this window is resizable.
    pub fn start_window_resize(&self, edge: ResizeEdge) {
        if self.is_resizable {
            self.platform_window.start_window_resize(edge);
        }
    }

    /// Linux (wayland) only: Set the window's input region, the area that receives pointer
    /// and touch input. Events outside it pass through to whatever is below the window.
    ///
    /// - `Some(rects)` restricts input to the union of `rects`, in window coordinates.
    /// - `Some(&[])` is an empty region, so the window receives no pointer or touch input.
    /// - `None` resets the region to the default, so the whole window receives input again.
    pub fn set_input_region(&self, region: Option<&[Bounds<Pixels>]>) {
        self.platform_window.set_input_region(region);
    }

    /// Return the `WindowBounds` to indicate that how a window should be opened
    /// after it has been closed
    pub fn window_bounds(&self) -> WindowBounds {
        self.platform_window.window_bounds()
    }

    /// Return the `WindowBounds` excluding insets (Wayland and X11)
    pub fn inner_window_bounds(&self) -> WindowBounds {
        self.platform_window.inner_window_bounds()
    }

    /// Encode the window's native restorable state into an opaque blob.
    /// Returns `None` on platforms without native state restoration or if encoding fails.
    pub fn native_window_state(&self) -> Option<Vec<u8>> {
        self.platform_window.native_window_state()
    }

    /// Restore the window's native state from a blob previously produced
    /// by [`Window::native_window_state`]. A no-op on platforms without native state restoration.
    pub fn restore_native_window_state(&self, state: &[u8]) {
        self.platform_window.restore_native_window_state(state);
    }

    /// Dispatch the given action on the currently focused element.
    pub fn dispatch_action(&mut self, action: Box<dyn Action>, cx: &mut App) {
        let focus_id = self.focused(cx).map(|handle| handle.id);

        let window = self.handle;
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    let node_id = window.focus_node_id_in_rendered_frame(focus_id);
                    window.dispatch_action_on_node(node_id, action.as_ref(), cx);
                })
                .log_err();
        })
    }

    pub(crate) fn dispatch_keystroke_observers(
        &mut self,
        keystroke: &Keystroke,
        input_preference: InputPreference,
        action: Option<&dyn Action>,
        context_stack: Vec<KeyContext>,
        cx: &mut App,
    ) {
        cx.keystroke_observers.clone().retain(&(), move |callback| {
            (callback)(
                &KeystrokeEvent {
                    keystroke: keystroke.clone(),
                    input_preference,
                    action: action.map(|action| action.boxed_clone()),
                    context_stack: context_stack.clone(),
                },
                self,
                cx,
            )
        });
    }

    pub(crate) fn dispatch_keystroke_interceptors(
        &mut self,
        keystroke: &Keystroke,
        input_preference: InputPreference,
        context_stack: Vec<KeyContext>,
        cx: &mut App,
    ) {
        cx.keystroke_interceptors
            .clone()
            .retain(&(), move |callback| {
                (callback)(
                    &KeystrokeEvent {
                        keystroke: keystroke.clone(),
                        input_preference,
                        action: None,
                        context_stack: context_stack.clone(),
                    },
                    self,
                    cx,
                )
            });
    }

    /// Schedules the given function to be run at the end of the current effect cycle, allowing entities
    /// that are currently on the stack to be returned to the app.
    pub fn defer(&self, cx: &mut App, f: impl FnOnce(&mut Window, &mut App) + 'static) {
        let handle = self.handle;
        cx.defer(move |cx| {
            handle.update(cx, |_, window, cx| f(window, cx)).ok();
        });
    }

    /// Subscribe to events emitted by a entity.
    /// The entity to which you're subscribing must implement the [`EventEmitter`] trait.
    /// The callback will be invoked a handle to the emitting entity, the event, and a window context for the current window.
    pub fn observe<T: 'static>(
        &mut self,
        observed: &Entity<T>,
        cx: &mut App,
        mut on_notify: impl FnMut(Entity<T>, &mut Window, &mut App) + 'static,
    ) -> Subscription {
        let entity_id = observed.entity_id();
        let observed = observed.downgrade();
        let window_handle = self.handle;
        cx.new_observer(
            entity_id,
            Box::new(move |cx| {
                window_handle
                    .update(cx, |_, window, cx| {
                        if let Some(handle) = observed.upgrade() {
                            on_notify(handle, window, cx);
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false)
            }),
        )
    }

    /// Subscribe to events emitted by a entity.
    /// The entity to which you're subscribing must implement the [`EventEmitter`] trait.
    /// The callback will be invoked a handle to the emitting entity, the event, and a window context for the current window.
    pub fn subscribe<Emitter, Evt>(
        &mut self,
        entity: &Entity<Emitter>,
        cx: &mut App,
        mut on_event: impl FnMut(Entity<Emitter>, &Evt, &mut Window, &mut App) + 'static,
    ) -> Subscription
    where
        Emitter: EventEmitter<Evt>,
        Evt: 'static,
    {
        let entity_id = entity.entity_id();
        let handle = entity.downgrade();
        let window_handle = self.handle;
        cx.new_subscription(
            entity_id,
            (
                TypeId::of::<Evt>(),
                Box::new(move |event, cx| {
                    window_handle
                        .update(cx, |_, window, cx| {
                            if let Some(entity) = handle.upgrade() {
                                let event = event.downcast_ref().expect("invalid event type");
                                on_event(entity, event, window, cx);
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false)
                }),
            ),
        )
    }

    /// Register a callback to be invoked when the given `Entity` is released.
    pub fn observe_release<T>(
        &self,
        entity: &Entity<T>,
        cx: &mut App,
        mut on_release: impl FnOnce(&mut T, &mut Window, &mut App) + 'static,
    ) -> Subscription
    where
        T: 'static,
    {
        let entity_id = entity.entity_id();
        let window_handle = self.handle;
        let (subscription, activate) = cx.release_listeners.insert(
            entity_id,
            Box::new(move |entity, cx| {
                let entity = entity.downcast_mut().expect("invalid entity type");
                let _ = window_handle.update(cx, |_, window, cx| on_release(entity, window, cx));
            }),
        );
        activate();
        subscription
    }

    /// Creates an [`AsyncWindowContext`], which has a static lifetime and can be held across
    /// await points in async code.
    pub fn to_async(&self, cx: &App) -> AsyncWindowContext {
        AsyncWindowContext::new_context(cx.to_async(), self.handle)
    }

    /// Schedule the given closure to be run directly after the current frame is rendered.
    pub fn on_next_frame(&self, callback: impl FnOnce(&mut Window, &mut App) + 'static) {
        RefCell::borrow_mut(&self.next_frame_callbacks).push(Box::new(callback));
        self.platform_window.schedule_frame();
        // Next-frame callbacks create frame demand without dirtying the
        // window, so the platform's frame source must be woken explicitly.
        self.invalidator.wake_platform();
    }

    /// Schedule a frame to be drawn on the next animation frame.
    ///
    /// This is useful for elements that need to animate continuously, such as a video player or an animated GIF.
    /// It will cause the window to redraw on the next frame, even if no other changes have occurred.
    ///
    /// If called from within a view, it will notify that view on the next frame. Otherwise, it will refresh the entire window.
    ///
    /// Callers driving purely decorative animations (spinners, pulses, and the
    /// like) should prefer [`AnimationExt::with_animation`](crate::AnimationExt::with_animation),
    /// which automatically respects [`App::reduce_motion`]. When using this
    /// method directly for decorative motion, check [`App::reduce_motion`]
    /// and skip the frame request when it is set.
    pub fn request_animation_frame(&self) {
        let entity = self.current_view();
        self.on_next_frame(move |_, cx| cx.notify(entity));
    }

    /// Runs all callbacks scheduled via [`Self::on_next_frame`], returning how many ran.
    ///
    /// Tests have no platform frame loop, so this simulates the delivery of the
    /// next frame.
    #[cfg(any(test, feature = "test-support"))]
    pub fn simulate_next_frame(&mut self, cx: &mut App) -> usize {
        let callbacks = self.next_frame_callbacks.take();
        let count = callbacks.len();
        for callback in callbacks {
            callback(self, cx);
        }
        count
    }

    /// Spawn the future returned by the given closure on the application thread pool.
    /// The closure is provided a handle to the current window and an `AsyncWindowContext` for
    /// use within your future.
    #[track_caller]
    pub fn spawn<AsyncFn, R>(&self, cx: &App, f: AsyncFn) -> Task<R>
    where
        R: 'static,
        AsyncFn: AsyncFnOnce(&mut AsyncWindowContext) -> R + 'static,
    {
        let handle = self.handle;
        cx.spawn(async move |app| {
            let mut async_window_cx = AsyncWindowContext::new_context(app.clone(), handle);
            f(&mut async_window_cx).await
        })
    }

    /// Spawn the future returned by the given closure on the application thread
    /// pool, with the given priority. The closure is provided a handle to the
    /// current window and an `AsyncWindowContext` for use within your future.
    #[track_caller]
    pub fn spawn_with_priority<AsyncFn, R>(
        &self,
        priority: Priority,
        cx: &App,
        f: AsyncFn,
    ) -> Task<R>
    where
        R: 'static,
        AsyncFn: AsyncFnOnce(&mut AsyncWindowContext) -> R + 'static,
    {
        let handle = self.handle;
        cx.spawn_with_priority(priority, async move |app| {
            let mut async_window_cx = AsyncWindowContext::new_context(app.clone(), handle);
            f(&mut async_window_cx).await
        })
    }

    /// Notify the window that its bounds have changed.
    ///
    /// This updates internal state like `viewport_size` and `scale_factor` from
    /// the platform window, then notifies observers. Normally called automatically
    /// by the platform's resize callback, but exposed publicly for test infrastructure.
    pub fn bounds_changed(&mut self, cx: &mut App) {
        self.scale_factor = self.platform_window.scale_factor();
        self.viewport_size = self.platform_window.content_size();
        self.mouse_position = self.platform_window.mouse_position();

        self.refresh();

        self.bounds_observers
            .clone()
            .retain(&(), |callback| callback(self, cx));
    }

    fn display_changed(handle: AnyWindowHandle, cx: &mut App) {
        let moved_to = handle
            .update(cx, |_, window, _| {
                let display_id = window.platform_window.display().map(|display| display.id());
                let moved = display_id != window.display_id;
                window.display_id = display_id;
                moved.then_some(display_id)
            })
            .log_err()
            .flatten();
        let Some(display_id) = moved_to else {
            return;
        };
        // The platform's notifications about the window and about displays
        // arrive in no guaranteed order, so make sure App knows the display
        // before the window's observers read its state.
        if let Some(display_id) = display_id
            && !cx.knows_display(display_id)
        {
            cx.displays_changed();
        }
        handle
            .update(cx, |_, window, cx| window.notify_display_observers(cx))
            .log_err();
    }

    pub(crate) fn notify_display_observers(&mut self, cx: &mut App) {
        self.display_observers
            .clone()
            .retain(&(), |callback| callback(self, cx));
    }

    /// The time between refreshes of the display the window is on, as of the
    /// platform's last display change notification. Variable refresh rate
    /// displays report their maximum rate. Returns `None` when the platform
    /// doesn't report it.
    pub fn refresh_interval(&self, cx: &App) -> Option<Duration> {
        cx.display_refresh_interval(self.display_id?)
    }

    /// Registers a callback invoked when the window moves to another display
    /// or its display's properties change, for example its refresh
    /// interval. [`Self::refresh_interval`] already returns the new value
    /// when the callback runs.
    pub fn observe_window_display(
        &self,
        mut callback: impl FnMut(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let (subscription, activate) = self.display_observers.insert(
            (),
            Box::new(move |window, cx| {
                callback(window, cx);
                true
            }),
        );
        activate();
        subscription
    }

    /// Returns the bounds of the current window in the global coordinate space, which could span across multiple displays.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.platform_window.bounds()
    }

    /// Returns the regions of this window obscured by system UI and the keyboard.
    pub fn insets(&self) -> WindowInsets {
        self.platform_window.insets()
    }

    /// Renders the current frame's scene to a texture and returns the pixel data as an RGBA image.
    /// This does not present the frame to screen - useful for visual testing where we want
    /// to capture what would be rendered without displaying it or requiring the window to be visible.
    #[cfg(any(test, feature = "test-support"))]
    pub fn render_to_image(&self) -> anyhow::Result<image::RgbaImage> {
        self.platform_window
            .render_to_image(&self.rendered_frame.scene)
    }

    /// Returns the quads in the most recently rendered frame's scene, so tests can assert on
    /// painted output without rasterizing the frame. Quad bounds are in scaled pixels and are
    /// not clipped. Nested alpha-mask content is included, but mask geometry is excluded; each quad carries the content mask it will be clipped to when drawn. Quads
    /// whose bounds don't intersect their content mask are culled at paint time and won't appear.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_quads(&self) -> Vec<Quad> {
        self.rendered_frame
            .scene
            .painted_contents()
            .into_iter()
            .flat_map(|scene| scene.quads.iter().cloned())
            .collect()
    }

    /// Returns quad geometry from alpha-mask subtrees in the last rendered frame.
    /// Includes nested mask and blend groups; ordinary content quads are excluded.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_alpha_mask_quads(&self) -> Vec<Quad> {
        fn visit(scene: &crate::Scene, mask_depth: usize, quads: &mut Vec<Quad>) {
            if let Some(passes) = scene.compositing_passes() {
                for pass in passes {
                    match pass {
                        crate::ScenePass::Paint(scene) => {
                            if mask_depth > 0 {
                                quads.extend(scene.quads.iter().copied());
                            }
                        }
                        crate::ScenePass::AlphaMask { content, mask } => {
                            visit(content, mask_depth, quads);
                            visit(mask, mask_depth + 1, quads);
                        }
                        crate::ScenePass::Blend { content, .. } => visit(content, mask_depth, quads),
                    }
                }
            } else if mask_depth > 0 {
                quads.extend(scene.quads.iter().copied());
            }
        }
        let mut quads = Vec::new();
        visit(&self.rendered_frame.scene, 0, &mut quads);
        quads
    }

    /// Returns the underlines in the most recently rendered frame's scene.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_underlines(&self) -> Vec<Underline> {
        self.rendered_frame
            .scene
            .painted_contents()
            .into_iter()
            .flat_map(|scene| scene.underlines.iter().cloned())
            .collect()
    }

    /// Returns monochrome sprites from the last frame, including text glyphs and SVGs.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_monochrome_sprites(&self) -> Vec<crate::MonochromeSprite> {
        self.rendered_frame
            .scene
            .painted_contents()
            .into_iter()
            .flat_map(|scene| scene.monochrome_sprites.iter().cloned())
            .collect()
    }

    /// Returns subpixel text sprites from the last frame.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_subpixel_sprites(&self) -> Vec<crate::SubpixelSprite> {
        self.rendered_frame
            .scene
            .painted_contents()
            .into_iter()
            .flat_map(|scene| scene.subpixel_sprites.iter().cloned())
            .collect()
    }

    /// Returns shadows from the last frame, so tests can verify focus outlines.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_shadows(&self) -> Vec<crate::Shadow> {
        self.rendered_frame
            .scene
            .painted_contents()
            .into_iter()
            .flat_map(|scene| scene.shadows.iter().cloned())
            .collect()
    }

    /// Visits painted content passes, excluding alpha-mask geometry.
    #[cfg(any(test, feature = "test-support"))]
    fn visit_painted_content_scenes(&self, mut observe: impl FnMut(&crate::Scene, usize)) {
        fn visit(scene: &crate::Scene, depth: usize, observe: &mut impl FnMut(&crate::Scene, usize)) {
            if let Some(passes) = scene.compositing_passes() {
                for pass in passes {
                    match pass {
                        crate::ScenePass::Paint(scene) => observe(&scene, depth),
                        crate::ScenePass::AlphaMask { content, .. } => visit(content, depth + 1, observe),
                        crate::ScenePass::Blend { content, .. } => visit(content, depth, observe),
                    }
                }
            } else {
                observe(scene, depth);
            }
        }
        visit(&self.rendered_frame.scene, 0, &mut observe);
    }

    /// Returns painted content quads paired with alpha-mask depth in paint-pass order.
    /// Mask geometry is excluded; a zero depth identifies content outside alpha masks.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_quads_with_mask_depths(&self) -> Vec<(Quad, usize)> {
        let mut quads = Vec::new();
        self.visit_painted_content_scenes(|scene, depth| {
            quads.extend(scene.quads.iter().copied().map(|quad| (quad, depth)));
        });
        quads
    }

    /// Returns each painted shadow's alpha-mask nesting depth, excluding mask geometry.
    #[cfg(any(test, feature = "test-support"))]
    pub fn painted_shadow_mask_depths(&self) -> Vec<usize> {
        let mut depths = Vec::new();
        self.visit_painted_content_scenes(|scene, depth| {
            depths.extend(std::iter::repeat_n(depth, scene.shadows.len()));
        });
        depths
    }

    /// Set the content size of the window.
    pub fn resize(&mut self, size: Size<Pixels>) {
        self.platform_window.resize(size);
    }

    /// Returns whether or not the window is currently fullscreen
    pub fn is_fullscreen(&self) -> bool {
        self.platform_window.is_fullscreen()
    }

    /// Returns whether the window is currently in simple (borderless) fullscreen,
    /// where it covers the entire screen including the menu bar and notch area.
    /// Always `false` on platforms other than macOS.
    pub fn is_simple_fullscreen(&self) -> bool {
        self.platform_window.is_simple_fullscreen()
    }

    pub(crate) fn appearance_changed(&mut self, cx: &mut App) {
        self.appearance = self.platform_window.appearance();

        self.appearance_observers
            .clone()
            .retain(&(), |callback| callback(self, cx));
    }

    pub(crate) fn button_layout_changed(&mut self, cx: &mut App) {
        self.button_layout_observers
            .clone()
            .retain(&(), |callback| callback(self, cx));
    }

    /// Returns the appearance of the current window.
    pub fn appearance(&self) -> WindowAppearance {
        self.appearance
    }

    /// Returns the size of the drawable area within the window.
    pub fn viewport_size(&self) -> Size<Pixels> {
        self.viewport_size
    }

    /// Returns the platform's visible viewport in window-local logical pixels.
    ///
    /// Unlike `viewport_size`, this can shrink or move when the keyboard opens.
    /// During drawing this is a consistent frame snapshot. Outside drawing it
    /// reflects the latest platform sample, not a synchronous geometry query.
    pub fn visual_viewport_bounds(&self) -> Bounds<Pixels> {
        self.platform_window.visual_viewport_bounds()
    }

    /// Returns a conservative rectangle avoiding platform-known obscured content.
    ///
    /// Intersects the visual viewport with the full layout area inset by system
    /// safe areas and keyboard occlusion. Unknown overlays cannot be excluded.
    pub fn fully_visible_bounds(&self) -> Bounds<Pixels> {
        let insets = self.platform_window.insets().effective();
        let viewport = self.viewport_size();
        let left = insets.left.max(Pixels::ZERO).min(viewport.width);
        let top = insets.top.max(Pixels::ZERO).min(viewport.height);
        let right = (viewport.width - insets.right.max(Pixels::ZERO)).max(left);
        let bottom = (viewport.height - insets.bottom.max(Pixels::ZERO)).max(top);
        let safe_bounds = Bounds::from_corners(point(left, top), point(right, bottom));
        let mut visible = safe_bounds.intersect(&self.visual_viewport_bounds());
        visible.size.width = visible.size.width.max(Pixels::ZERO);
        visible.size.height = visible.size.height.max(Pixels::ZERO);
        visible
    }

    /// Requests the virtual keyboard for the currently focused text input.
    ///
    /// Call from a user gesture on platforms that require one. The platform may
    /// decline the request; this does not change focus or the layout viewport.
    pub fn request_virtual_keyboard(&self) {
        self.platform_window.show_soft_keyboard();
    }

    /// Requests dismissal of the virtual keyboard without changing GPUI focus.
    pub fn dismiss_virtual_keyboard(&self) {
        self.platform_window.hide_soft_keyboard();
    }

    /// Returns whether this window is focused by the operating system (receiving key events).
    pub fn is_window_active(&self) -> bool {
        self.active.get()
    }

    /// Returns whether this window is considered to be the window
    /// that currently owns the mouse cursor.
    /// On mac, this is equivalent to `is_window_active`.
    pub fn is_window_hovered(&self) -> bool {
        if cfg!(any(
            target_os = "windows",
            target_os = "linux",
            target_os = "freebsd"
        )) {
            self.hovered.get()
        } else {
            self.is_window_active()
        }
    }

    /// Toggle zoom on the window.
    pub fn zoom_window(&self) {
        self.platform_window.zoom();
    }

    /// Opens the native title bar context menu, useful when implementing client side decorations (Wayland and X11)
    pub fn show_window_menu(&self, position: Point<Pixels>) {
        self.platform_window.show_window_menu(position)
    }

    /// Handle window movement for Linux and macOS.
    /// Tells the compositor to take control of window movement (Wayland and X11)
    ///
    /// Events may not be received during a move operation.
    pub fn start_window_move(&self) {
        self.platform_window.start_window_move()
    }

    /// When using client side decorations, set this to the width of the invisible decorations (Wayland and X11)
    pub fn set_client_inset(&mut self, inset: Pixels) {
        self.client_inset = Some(inset);
        self.platform_window.set_client_inset(inset);
    }

    /// Returns the client_inset value by [`Self::set_client_inset`].
    pub fn client_inset(&self) -> Option<Pixels> {
        self.client_inset
    }

    /// Returns whether the title bar window controls need to be rendered by the application (Wayland and X11)
    pub fn window_decorations(&self) -> Decorations {
        self.platform_window.window_decorations()
    }

    /// Returns whether this window is resizable.
    pub fn is_resizable(&self) -> bool {
        self.is_resizable
    }

    /// Returns whether this window is minimizable.
    pub fn is_minimizable(&self) -> bool {
        self.is_minimizable
    }

    /// Returns the controls supported by the platform.
    pub fn window_controls(&self) -> WindowControls {
        self.platform_window.window_controls()
    }

    /// Updates the window's title at the platform level.
    pub fn set_window_title(&mut self, title: &str) {
        self.platform_window.set_title(title);
        self.a11y.set_window_title(title.to_string());
    }

    /// Sets the position of the macOS traffic light buttons.
    #[cfg(target_os = "macos")]
    pub fn set_traffic_light_position(&self, position: Point<Pixels>) {
        self.platform_window.set_traffic_light_position(position);
    }

    /// Sets the application identifier.
    pub fn set_app_id(&mut self, app_id: &str) {
        self.platform_window.set_app_id(app_id);
    }

    /// Sets the window background appearance.
    pub fn set_background_appearance(&self, background_appearance: WindowBackgroundAppearance) {
        self.platform_window
            .set_background_appearance(background_appearance);
    }

    /// Mark the window as dirty at the platform level.
    pub fn set_window_edited(&mut self, edited: bool) {
        self.platform_window.set_edited(edited);
    }

    /// Set the path of the file this window represents.
    /// On macOS, this sets the window's accessibility document property (AXDocument).
    pub fn set_document_path(&self, path: Option<&std::path::Path>) {
        self.platform_window.set_document_path(path);
    }

    /// Determine the display on which the window is visible.
    pub fn display(&self, cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
        cx.platform
            .displays()
            .into_iter()
            .find(|display| Some(display.id()) == self.display_id)
    }

    /// Show the platform character palette.
    pub fn show_character_palette(&self) {
        self.platform_window.show_character_palette();
    }

    /// The scale factor of the display associated with the window. For example, it could
    /// return 2.0 for a "retina" display, indicating that each logical pixel should actually
    /// be rendered as two pixels on screen.
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    /// Overrides the display scale factor for tests.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_scale_factor(&mut self, scale_factor: f32) {
        self.scale_factor = scale_factor;
        self.refresh();
    }

    /// The size of an em for the base font of the application. Adjusting this value allows the
    /// UI to scale, just like zooming a web page.
    pub fn rem_size(&self) -> Pixels {
        self.rem_size_override_stack
            .last()
            .copied()
            .unwrap_or(self.rem_size)
    }

    /// Sets the size of an em for the base font of the application. Adjusting this value allows the
    /// UI to scale, just like zooming a web page.
    pub fn set_rem_size(&mut self, rem_size: impl Into<Pixels>) {
        self.rem_size = rem_size.into();
    }

    /// Acquire a globally unique identifier for the given ElementId.
    /// Only valid for the duration of the provided closure.
    pub fn with_global_id<R>(
        &mut self,
        element_id: ElementId,
        f: impl FnOnce(&GlobalElementId, &mut Self) -> R,
    ) -> R {
        self.with_id(element_id, |this| {
            let global_id = this.element_id_stack.global_id();

            f(&global_id, this)
        })
    }

    /// Calls the provided closure with the element ID pushed on the stack.
    #[inline]
    pub fn with_id<R>(
        &mut self,
        element_id: impl Into<ElementId>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.element_id_stack.push(element_id.into());
        let result = f(self);
        self.element_id_stack.pop();
        result
    }

    /// Executes the provided function with the specified rem size.
    ///
    /// This method must only be called as part of element drawing.
    // This function is called in a highly recursive manner in editor
    // prepainting, make sure its inlined to reduce the stack burden
    #[inline]
    pub fn with_rem_size<F, R>(&mut self, rem_size: Option<impl Into<Pixels>>, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        self.invalidator.debug_assert_paint_or_prepaint();

        if let Some(rem_size) = rem_size {
            self.rem_size_override_stack.push(rem_size.into());
            let result = f(self);
            self.rem_size_override_stack.pop();
            result
        } else {
            f(self)
        }
    }

    /// The line height associated with the current text style.
    pub fn line_height(&self) -> Pixels {
        self.text_style().line_height_in_pixels(self.rem_size())
    }

    /// Rounds a logical value to the nearest device pixel.
    #[inline]
    pub fn pixel_snap(&self, value: Pixels) -> Pixels {
        px(round_to_device_pixel(value.0, self.scale_factor()) / self.scale_factor())
    }

    /// f64 variant of [`Self::pixel_snap`].
    #[inline]
    pub fn pixel_snap_f64(&self, value: f64) -> f64 {
        let scale_factor = f64::from(self.scale_factor());
        round_half_toward_zero_f64(value * scale_factor) / scale_factor
    }

    /// Snaps a bounds' origin and size to the nearest device pixel.
    #[inline]
    pub fn pixel_snap_bounds(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        bounds.map(|c| self.pixel_snap(c))
    }

    /// Snaps a point's coordinates to the nearest device pixel.
    #[inline]
    pub fn pixel_snap_point(&self, position: Point<Pixels>) -> Point<Pixels> {
        position.map(|c| self.pixel_snap(c))
    }

    /// Returns the snapped device-space bounds used to paint an underline.
    pub fn underline_bounds(
        &self,
        origin: Point<Pixels>,
        width: Pixels,
        style: &UnderlineStyle,
    ) -> Bounds<ScaledPixels> {
        let scale_factor = self.scale_factor();
        let thickness = self.snap_stroke(style.thickness);
        let height = if style.wavy {
            ScaledPixels(thickness.0 * 3.)
        } else {
            thickness
        };
        Bounds {
            origin: origin.map(|c| ScaledPixels(round_to_device_pixel(c.0, scale_factor))),
            size: size(self.snap_stroke(width), height),
        }
    }

    /// Paints an underline excluding absolute device-space horizontal spans.
    pub fn paint_underline_with_exclusions(
        &mut self,
        origin: Point<Pixels>,
        width: Pixels,
        style: &UnderlineStyle,
        exclusions: &[Range<ScaledPixels>],
    ) {
        self.invalidator.debug_assert_paint();
        let underline = self.underline(origin, width, style);
        if exclusions.is_empty() {
            self.insert_element_primitive(underline);
            return;
        }

        let bounds = underline.bounds.intersect(&underline.content_mask.bounds);
        if bounds.is_empty() {
            return;
        }

        let mut exclusions = exclusions
            .iter()
            .filter_map(|span| {
                let start = span.start.max(bounds.left());
                let end = span.end.min(bounds.right());
                (start < end).then_some(start..end)
            })
            .collect::<SmallVec<[_; 4]>>();
        if exclusions.is_empty() {
            self.insert_element_primitive(underline);
            return;
        }
        exclusions.sort_unstable_by_key(|span| span.start);

        let mut paint_span = |start, end| {
            self.insert_element_primitive(Underline {
                content_mask: ContentMask {
                    bounds: Bounds::from_corners(
                        point(start, bounds.top()),
                        point(end, bounds.bottom()),
                    ),
                },
                ..underline
            });
        };
        let mut start = bounds.left();
        for exclusion in exclusions {
            if start < exclusion.start {
                paint_span(start, exclusion.start);
            }
            start = start.max(exclusion.end);
        }
        if start < bounds.right() {
            paint_span(start, bounds.right());
        }
    }

    fn underline(&self, origin: Point<Pixels>, width: Pixels, style: &UnderlineStyle) -> Underline {
        Underline {
            order: 0,
            pad: 0,
            bounds: self.underline_bounds(origin, width, style),
            content_mask: self.snapped_content_mask(),
            color: style
                .color
                .unwrap_or_default()
                .opacity(self.element_opacity()),
            thickness: self.snap_stroke(style.thickness),
            wavy: style.wavy.into(),
        }
    }

    #[inline]
    fn snap_bounds(&self, bounds: Bounds<Pixels>) -> Bounds<ScaledPixels> {
        let scale_factor = self.scale_factor();
        let left = round_to_device_pixel(bounds.left().0, scale_factor);
        let top = round_to_device_pixel(bounds.top().0, scale_factor);
        let right = round_to_device_pixel(bounds.right().0, scale_factor).max(left);
        let bottom = round_to_device_pixel(bounds.bottom().0, scale_factor).max(top);
        Bounds::from_corners(
            point(ScaledPixels(left), ScaledPixels(top)),
            point(ScaledPixels(right), ScaledPixels(bottom)),
        )
    }

    /// Rounds half-to-zero but clamps any non-zero input up to 1 dp so thin strokes do not disappear.
    #[inline]
    fn snap_stroke(&self, value: Pixels) -> ScaledPixels {
        ScaledPixels(round_stroke_to_device_pixel(value.0, self.scale_factor()))
    }

    #[inline]
    fn snap_border_widths(&self, edges: Edges<Pixels>) -> Edges<ScaledPixels> {
        edges.map(|e| self.snap_stroke(*e))
    }

    /// Floors the near edge and ceils the far edge, producing a strict superset of the raw region.
    #[inline]
    fn cover_bounds(&self, bounds: Bounds<Pixels>) -> Bounds<ScaledPixels> {
        let scale_factor = self.scale_factor();
        let left = floor_to_device_pixel(bounds.left().0, scale_factor);
        let top = floor_to_device_pixel(bounds.top().0, scale_factor);
        let right = ceil_to_device_pixel(bounds.right().0, scale_factor).max(left);
        let bottom = ceil_to_device_pixel(bounds.bottom().0, scale_factor).max(top);
        Bounds::from_corners(
            point(ScaledPixels(left), ScaledPixels(top)),
            point(ScaledPixels(right), ScaledPixels(bottom)),
        )
    }

    #[inline]
    fn snapped_content_mask(&self) -> ContentMask<ScaledPixels> {
        ContentMask {
            bounds: self.cover_bounds(self.content_mask().bounds),
        }
    }

    /// Call to prevent the default action of an event. Currently only used to prevent
    /// parent elements from becoming focused on mouse down.
    pub fn prevent_default(&mut self) {
        self.default_prevented = true;
    }

    /// Obtain whether default has been prevented for the event currently being dispatched.
    pub fn default_prevented(&self) -> bool {
        self.default_prevented
    }

    /// Keeps a continuous scroll gesture and its momentum on one viewport.
    /// A new contact or discrete wheel event clears ownership before dispatch.
    pub fn claim_scroll_gesture(&mut self, viewport: &crate::ScrollHandle) {
        self.scroll_gesture_owner = Some(viewport.clone());
    }

    /// Releases ownership when this viewport's gesture ends or it unmounts.
    pub fn release_scroll_gesture(&mut self, viewport: &crate::ScrollHandle) {
        if self
            .scroll_gesture_owner
            .as_ref()
            .is_some_and(|owner| owner.same_viewport(viewport))
        {
            self.scroll_gesture_owner = None;
        }
    }

    pub(crate) fn owns_scroll_gesture(&self, viewport: &crate::ScrollHandle) -> bool {
        self.scroll_gesture_owner.as_ref().is_some_and(|owner| owner.same_viewport(viewport))
    }

    pub(crate) fn accepts_scroll_gesture(&self, viewport: &crate::ScrollHandle) -> bool {
        self.scroll_gesture_owner
            .as_ref()
            .is_none_or(|owner| owner.same_viewport(viewport))
    }

    /// Determine whether the given action is available along the dispatch path to the currently focused element.
    pub fn is_action_available(&self, action: &dyn Action, cx: &App) -> bool {
        let node_id =
            self.focus_node_id_in_rendered_frame(self.focused(cx).map(|handle| handle.id));
        self.rendered_frame
            .dispatch_tree
            .is_action_available(action, node_id)
    }

    /// Determine whether the given action is available along the dispatch path to the given focus_handle.
    pub fn is_action_available_in(&self, action: &dyn Action, focus_handle: &FocusHandle) -> bool {
        let node_id = self.focus_node_id_in_rendered_frame(Some(focus_handle.id));
        self.rendered_frame
            .dispatch_tree
            .is_action_available(action, node_id)
    }

    /// The position of the mouse relative to the window.
    pub fn mouse_position(&self) -> Point<Pixels> {
        self.mouse_position
    }

    /// Captures the pointer for the given hitbox. While captured, all mouse move and mouse up
    /// events will be routed to listeners that check this hitbox's `is_hovered` status,
    /// regardless of actual hit testing. This enables drag operations that continue
    /// even when the pointer moves outside the element's bounds.
    ///
    /// The capture is automatically released on mouse up.
    pub fn capture_pointer(&mut self, hitbox_id: HitboxId) {
        if self.pointer_lock.is_some_and(|lock| lock.owner != hitbox_id) {
            self.cancel_pointer_lock();
        }
        self.captured_hitbox = Some(hitbox_id);
    }

    /// Releases any active pointer capture.
    pub fn release_pointer(&mut self) {
        self.cancel_pointer_lock();
        self.captured_hitbox = None;
    }

    /// Whether the platform supports unbounded relative pointer input.
    pub fn supports_pointer_lock(&self) -> bool {
        self.platform_window.supports_pointer_lock()
    }

    /// Locks native motion to the current captured hitbox. Failure leaves it unlocked.
    pub fn lock_pointer(&mut self, owner: HitboxId) -> Result<PointerLockId> {
        anyhow::ensure!(self.captured_hitbox == Some(owner), "pointer lock requires capture: owner={owner:?}");
        anyhow::ensure!(self.pointer_lock().is_none(), "pointer lock is already owned");
        anyhow::ensure!(self.supports_pointer_lock(), "native pointer lock is unsupported");
        let generation = NEXT_POINTER_LOCK_ID.fetch_update(
            std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed,
            |id| id.checked_add(1),
        ).map_err(|_| anyhow!("pointer-lock generation space exhausted"))?;
        let id = PointerLockId(generation);
        self.platform_window.lock_pointer(generation)?;
        self.pointer_lock = Some(PointerLockState { id, owner });
        Ok(id)
    }

    /// Returns active ownership, including native deactivation cleanup.
    pub fn pointer_lock(&self) -> Option<PointerLockId> {
        self.pointer_lock.filter(|lock| self.platform_window.pointer_lock() == Some(lock.id.0))
            .map(|lock| lock.id)
    }

    /// Transfers an existing session to the owner's regenerated hitbox during paint.
    /// Cached frames retain their original hitbox and do not need a new call.
    pub fn retain_pointer_lock(&mut self, id: PointerLockId, owner: HitboxId) -> Result<()> {
        anyhow::ensure!(self.pointer_lock() == Some(id), "stale pointer-lock retention: session={id:?}");
        self.pointer_lock.as_mut().unwrap().owner = owner;
        self.captured_hitbox = Some(owner);
        Ok(())
    }

    /// Releases exactly this session. A stale token cannot release another owner.
    pub fn unlock_pointer(&mut self, id: PointerLockId) -> Result<()> {
        anyhow::ensure!(self.pointer_lock.is_some_and(|lock| lock.id == id), "stale pointer unlock: session={id:?}");
        let result = if self.platform_window.pointer_lock() == Some(id.0) {
            self.platform_window.unlock_pointer(id.0)
        } else { Ok(()) };
        if self.platform_window.pointer_lock() != Some(id.0) {
            self.pointer_lock = None;
            self.captured_hitbox = None;
            self.refresh();
        }
        result
    }

    fn cancel_pointer_lock(&mut self) {
        if let Some(lock) = self.pointer_lock { self.unlock_pointer(lock.id).log_err(); }
    }

    /// Returns the hitbox that has captured the pointer, if any.
    pub fn captured_hitbox(&self) -> Option<HitboxId> {
        self.captured_hitbox
    }

    /// Captures the current long press for the given entity.
    ///
    /// The capture is released when the gesture ends or is cancelled, or when
    /// a replacement touch begins. A listener must also call
    /// [`Self::prevent_default`] on the started event to claim the gesture.
    pub fn capture_long_press<T: 'static>(&mut self, entity: &Entity<T>) {
        self.long_press_capture = Some(entity.entity_id());
    }

    /// Returns whether the given entity has captured the current long press.
    pub fn has_long_press_capture<T: 'static>(&self, entity: &Entity<T>) -> bool {
        self.long_press_capture == Some(entity.entity_id())
    }

    /// The current state of the keyboard's modifiers
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// Returns true if the last input event was keyboard-based (key press, tab navigation, etc.)
    /// This is used for focus-visible styling to show focus indicators only for keyboard navigation.
    pub fn last_input_was_keyboard(&self) -> bool {
        self.last_input_modality == InputModality::Keyboard
    }

    /// Returns whether the last input event came from a touch screen.
    pub fn last_input_was_touch(&self) -> bool {
        self.last_input_modality == InputModality::Touch
    }

    /// The current state of the keyboard's capslock
    pub fn capslock(&self) -> Capslock {
        self.capslock
    }

    /// Produces a new frame and assigns it to `rendered_frame`. To actually show
    /// the contents of the new [`Scene`], use [`Self::present`].
    #[profiling::function]
    pub fn draw(&mut self, cx: &mut App) -> ArenaClearNeeded {
        // Drain every draw in profiler builds so a previous frame's
        // first-invalidation timestamp can't be attributed to this one.
        #[cfg(feature = "profiler")]
        let frame_dirty = self.invalidator.take_frame_dirty();
        #[cfg(feature = "profiler")]
        self.window_profiler.begin_draw();

        // Set up the per-App arena for element allocation during this draw.
        // This ensures that multiple test Apps have isolated arenas.
        let arena_scope = ElementArenaScope::enter(&cx.element_arena);

        if self.platform_window.prepare_frame() {
            self.refresh();
        }
        self.invalidate_entities();
        cx.entities.clear_accessed();
        debug_assert!(self.rendered_entity_stack.is_empty());
        self.invalidator.set_dirty(false);
        self.requested_autoscroll = None;

        // Restore the previously-used input handler.
        // Place it back into a None slot (left by a previous .take()) so that
        // cached paint_range indices in reuse_paint find the handler at the
        // expected position.
        if let Some(input_handler) = self.platform_window.take_input_handler() {
            if let Some(slot) = self
                .rendered_frame
                .input_handlers
                .iter_mut()
                .rev()
                .find(|h| h.is_none())
            {
                *slot = Some(input_handler);
            } else {
                self.rendered_frame.input_handlers.push(Some(input_handler));
            }
        }
        if !cx.mode.skip_drawing() {
            self.draw_roots(cx);
            #[cfg(feature = "profiler")]
            {
                let viewport_size = self.viewport_size;
                let scale_factor = self.scale_factor();
                self.debug_frame_overlay.paint(
                    &mut self.next_frame.scene,
                    viewport_size,
                    scale_factor,
                );
            }
        }
        self.dirty_views.clear();
        self.next_frame.window_active = self.active.get();

        // Register requested input handler with the platform window.
        // Use .take() instead of .pop() to preserve Vec length, so that cached
        // paint_range indices remain valid for reuse_paint on the next frame.
        // Search backwards to find the last Some entry, since reuse_paint may
        // have copied None slots from the previous frame. (Fixes #50456)
        let focused_text_input = if let Some(mut input_handler) = self
            .next_frame
            .input_handlers
            .iter_mut()
            .rev()
            .find_map(|h| h.take())
        {
            let accepts_text_input = input_handler.accepts_text_input(self, cx);
            self.platform_window.set_input_handler(input_handler);
            self.focus.filter(|_| accepts_text_input)
        } else {
            None
        };
        self.apply_text_input_configuration(cx);
        let previous = mem::replace(&mut self.focused_text_input, focused_text_input);
        if previous.is_some() != focused_text_input.is_some() {
            self.platform_window
                .text_input_state_changed(if focused_text_input.is_some() {
                    TextInputStateChange::FocusGained
                } else {
                    TextInputStateChange::FocusLost
                });
        }

        self.layout_engine.as_mut().unwrap().clear();
        self.text_system().finish_frame();
        self.next_frame.finish(&mut self.rendered_frame);

        self.invalidator.set_phase(DrawPhase::Focus);
        let previous_focus_path = self.rendered_frame.focus_path();
        let previous_window_active = self.rendered_frame.window_active;
        mem::swap(&mut self.rendered_frame, &mut self.next_frame);
        self.next_frame.clear();
        if let Some(lock) = self.pointer_lock {
            if self.platform_window.pointer_lock() != Some(lock.id.0)
                || !self.rendered_frame.hitboxes.iter().any(|hitbox| hitbox.id == lock.owner)
            { self.cancel_pointer_lock(); }
        }
        self.a11y.prune_released_owners();
        let current_focus_path = self.rendered_frame.focus_path();
        let current_window_active = self.rendered_frame.window_active;
        let mut focus_before_listeners = self.focus;

        if previous_focus_path != current_focus_path
            || previous_window_active != current_window_active
        {
            if !previous_focus_path.is_empty() && current_focus_path.is_empty() {
                self.focus_lost_path = previous_focus_path.clone();
                self.focus_lost_listeners
                    .clone()
                    .retain(&(), |listener| listener(self, cx));
                self.focus_lost_path = SmallVec::new();
                // The focus-lost fallback (e.g. a workspace refocusing itself) may target
                // an element that isn't part of the element tree, in which case scheduling
                // a redraw below would dispatch focus-lost again, looping forever. Only
                // track focus movement caused by the focus listeners.
                focus_before_listeners = self.focus;
            }

            let event = WindowFocusEvent {
                previous_focus_path: if previous_window_active {
                    previous_focus_path
                } else {
                    Default::default()
                },
                current_focus_path: if current_window_active {
                    current_focus_path
                } else {
                    Default::default()
                },
            };
            self.focus_listeners
                .clone()
                .retain(&(), |listener| listener(&event, self, cx));
        }

        debug_assert!(self.rendered_entity_stack.is_empty());
        self.record_entities_accessed(cx);
        self.reset_cursor_style(cx);
        self.refreshing = false;
        self.invalidator.set_phase(DrawPhase::None);
        // Focus listeners run after painting. Preserve their explicit refresh
        // requests and any focus movement for the next frame, including cached views.
        let refresh_after_focus = mem::take(&mut self.refresh_after_focus);
        if refresh_after_focus || self.focus != focus_before_listeners {
            self.refresh();
        }
        self.needs_present.set(true);

        #[cfg(feature = "profiler")]
        {
            self.window_profiler
                .set_refresh_interval(self.refresh_interval(cx));
            let draw_duration = self
                .window_profiler
                .end_draw(frame_dirty.dirty_at, frame_dirty.invalidations);
            self.debug_frame_overlay.record_frame(draw_duration);
        }

        // Exit the scope to obtain the arena-clear token this draw owes; the
        // scope's teardown itself happens in `ElementArenaScope::drop`.
        arena_scope.exit(&cx.element_arena)
    }

    fn record_entities_accessed(&mut self, cx: &mut App) {
        let mut entities_ref = cx.entities.accessed_entities.get_mut();
        let mut entities = mem::take(entities_ref.deref_mut());
        let handle = self.handle;
        cx.record_entities_accessed(
            handle,
            // Try moving window invalidator into the Window
            self.invalidator.clone(),
            &entities,
        );
        let mut entities_ref = cx.entities.accessed_entities.get_mut();
        mem::swap(&mut entities, entities_ref.deref_mut());
    }

    fn invalidate_entities(&mut self) {
        let mut views = self.invalidator.take_views();
        for entity in views.drain() {
            self.mark_view_dirty(entity);
        }
        self.invalidator.replace_views(views);
    }

    #[profiling::function]
    fn present(&mut self) {
        if self.composition.borrow().geometry_dirty.get() {
            let composition = WindowComposition {
                platform_window: self.platform_window.as_ref(),
                state: self.composition.clone(),
            };
            if let Err(error) = composition.synchronize_platform_order() {
                log::error!("updating window composition geometry: {error:#}");
            }
        }
        let composition = self.composition.borrow();
        let layers = crate::composition::composed_scene_layers(
            &composition.tree,
            &self.rendered_frame.composition_surface_starts,
            self.rendered_frame.scene.len(),
        )
        .unwrap_or_else(|error| {
            log::error!("invalid window composition scene: {error:#}");
            vec![crate::ComposedSceneLayer {
                surface: composition.base_surface,
                ranges: vec![0..self.rendered_frame.scene.len()],
            }]
        });
        drop(composition);
        #[cfg(feature = "profiler")]
        let _foreground_turn = profiler::journal::foreground_turn();
        #[cfg(feature = "profiler")]
        let present_start = Instant::now();
        self.platform_window
            .draw_composed(crate::ComposedScene::new(
                &self.rendered_frame.scene,
                layers,
            ));
        #[cfg(feature = "profiler")]
        self.window_profiler.record_present(
            present_start,
            Instant::now(),
            self.active.get(),
            !self.next_frame_callbacks.borrow().is_empty(),
        );
        self.needs_present.set(false);
        profiling::finish_frame!();
    }

    /// Presents the most recently drawn frame if it hasn't been presented yet.
    #[cfg(all(test, feature = "profiler"))]
    pub fn present_if_needed(&mut self) {
        if self.needs_present.get() {
            self.present();
        }
    }

    /// Returns a snapshot of the current input-latency histograms.
    #[cfg(feature = "profiler")]
    pub fn input_latency_snapshot(&self) -> profiler::InputLatencySnapshot {
        self.window_profiler.input_latency_snapshot()
    }

    /// Returns a snapshot of the current frame-duration histograms.
    #[cfg(feature = "profiler")]
    pub fn frame_duration_snapshot(&self) -> profiler::FrameDurationSnapshot {
        self.window_profiler.frame_duration_snapshot()
    }

    /// Returns the current mode of the debug frame overlay.
    #[cfg(feature = "profiler")]
    pub fn debug_frame_overlay_mode(&self) -> DebugFrameOverlayMode {
        self.debug_frame_overlay.mode()
    }

    /// Sets the mode of the debug frame overlay and schedules a redraw.
    #[cfg(feature = "profiler")]
    pub fn set_debug_frame_overlay_mode(&mut self, mode: DebugFrameOverlayMode) {
        self.debug_frame_overlay.set_mode(mode);
        self.refresh();
    }

    /// Advances the debug frame overlay through its hidden, frame-time-only,
    /// and detailed modes.
    #[cfg(feature = "profiler")]
    pub fn cycle_debug_frame_overlay_mode(&mut self) {
        self.set_debug_frame_overlay_mode(self.debug_frame_overlay.mode().next());
    }

    /// Clears the debug frame overlay's frame-time statistics, except for the
    /// total frame count, and schedules a redraw.
    #[cfg(feature = "profiler")]
    pub fn reset_debug_frame_overlay_stats(&mut self) {
        self.debug_frame_overlay.reset_stats();
        self.refresh();
    }

    fn draw_roots(&mut self, cx: &mut App) {
        self.invalidator.set_phase(DrawPhase::Prepaint);
        self.tooltip_bounds.take();

        self.a11y.sync_active_flag();
        if self.a11y.is_active() {
            self.a11y.begin_frame();
        }

        let _inspector_width: Pixels = rems(30.0).to_pixels(self.rem_size());
        let root_size = {
            #[cfg(any(feature = "inspector", debug_assertions))]
            {
                if self.inspector.is_some() {
                    let mut size = self.viewport_size;
                    size.width = (size.width - _inspector_width).max(px(0.0));
                    size
                } else {
                    self.viewport_size
                }
            }
            #[cfg(not(any(feature = "inspector", debug_assertions)))]
            {
                self.viewport_size
            }
        };

        // Layout all root elements. Like the root element on the web, which
        // stretches to fill the viewport unless explicitly sized, window roots
        // fill the window when their size is `auto`.
        let scale_factor = self.scale_factor();
        #[cfg(feature = "profiler")]
        let request_layout_start = Instant::now();
        let mut root_element = self.root.as_ref().unwrap().clone().into_any_element();
        let root_layout_id = root_element.request_layout(self, cx);
        #[cfg(feature = "profiler")]
        let prepaint_start = Instant::now();
        self.layout_engine
            .as_mut()
            .unwrap()
            .stretch_auto_size_to_fill(root_layout_id, root_size, scale_factor);
        root_element.prepaint_as_root(Point::default(), root_size.into(), self, cx);

        #[cfg(any(feature = "inspector", debug_assertions))]
        let inspector_element = self.prepaint_inspector(_inspector_width, cx);

        self.prepaint_deferred_draws(cx);

        let mut prompt_element = None;
        let mut active_drag_element = None;
        let mut tooltip_element = None;
        if let Some(prompt) = self.prompt.take() {
            let mut element = prompt.view.any_view().into_any_element();
            let prompt_layout_id = element.request_layout(self, cx);
            self.layout_engine
                .as_mut()
                .unwrap()
                .stretch_auto_size_to_fill(prompt_layout_id, root_size, scale_factor);
            element.prepaint_as_root(Point::default(), root_size.into(), self, cx);
            prompt_element = Some(element);
            self.prompt = Some(prompt);
        } else if let Some(active_drag) = cx.active_drag.take() {
            let mut element = active_drag.view.clone().into_any_element();
            let offset = self.mouse_position() - active_drag.cursor_offset;
            element.prepaint_as_root(offset, AvailableSpace::min_size(), self, cx);
            active_drag_element = Some(element);
            cx.active_drag = Some(active_drag);
        } else {
            tooltip_element = self.prepaint_tooltip(cx);
        }

        self.mouse_hit_test = self.next_frame.hit_test(self.mouse_position);

        let base_surface = self.composition.borrow().base_surface;
        self.next_frame
            .composition_surface_starts
            .push((base_surface, self.next_frame.scene.len()));

        // Now actually paint the elements.
        #[cfg(feature = "profiler")]
        let paint_start = Instant::now();
        self.invalidator.set_phase(DrawPhase::Paint);
        root_element.paint(self, cx);

        #[cfg(any(feature = "inspector", debug_assertions))]
        self.paint_inspector(inspector_element, cx);

        // Deferred and window-level draws target the default GPUI overlay
        // surface. Other paint scopes may select additional GPUI surfaces.
        let overlay_surface = self.composition.borrow().overlay_surface;
        self.next_frame
            .composition_surface_starts
            .push((overlay_surface, self.next_frame.scene.len()));

        self.paint_deferred_draws(cx);

        if let Some(mut prompt_element) = prompt_element {
            prompt_element.paint(self, cx);
        } else if let Some(mut drag_element) = active_drag_element {
            drag_element.paint(self, cx);
        } else if let Some(mut tooltip_element) = tooltip_element {
            tooltip_element.paint(self, cx);
        }

        #[cfg(any(feature = "inspector", debug_assertions))]
        self.paint_inspector_hitbox(cx);

        #[cfg(feature = "profiler")]
        self.window_profiler
            .record_draw_phases(profiler::DrawPhases {
                request_layout: prepaint_start.duration_since(request_layout_start),
                prepaint: paint_start.duration_since(prepaint_start),
                paint: Instant::now().duration_since(paint_start),
            });

        // a11y may have been activated/deactivated halfway through the frame
        let a11y_active_start_of_frame = self.a11y.is_active();
        self.a11y.sync_active_flag();
        let a11y_active_end_of_frame = self.a11y.is_active();

        let should_send_a11y_update = a11y_active_start_of_frame && a11y_active_end_of_frame;

        if a11y_active_start_of_frame {
            // Harvest frame metadata for the debug dump while the live window
            // and frame are still in scope.
            let frame_info = crate::window::a11y::debug::FrameDebugInfo {
                viewport_size: self.viewport_size,
                scale_factor: self.scale_factor,
                tab_stop_count: self.next_frame.tab_stops.tab_stop_count(),
            };
            // clear the builder state regardless
            let tree_update = self.a11y.end_frame(frame_info);

            if should_send_a11y_update {
                log::debug!(
                    "Sending a11y tree update: {} nodes",
                    tree_update.nodes.len()
                );
                self.platform_window.a11y_tree_update(tree_update);
            }
        }
    }

    fn prepaint_tooltip(&mut self, cx: &mut App) -> Option<AnyElement> {
        // Use indexing instead of iteration to avoid borrowing self for the duration of the loop.
        for tooltip_request_index in (0..self.next_frame.tooltip_requests.len()).rev() {
            let Some(Some(tooltip_request)) = self
                .next_frame
                .tooltip_requests
                .get(tooltip_request_index)
                .cloned()
            else {
                log::error!("Unexpectedly absent TooltipRequest");
                continue;
            };
            let mut element = tooltip_request.tooltip.view.clone().into_any_element();
            let mouse_position = tooltip_request.tooltip.mouse_position;
            let tooltip_size = element.layout_as_root(AvailableSpace::min_size(), self, cx);

            let mut tooltip_bounds =
                Bounds::new(mouse_position + point(px(1.), px(1.)), tooltip_size);
            let window_bounds = Bounds {
                origin: Point::default(),
                size: self.viewport_size(),
            };

            if tooltip_bounds.right() > window_bounds.right() {
                let new_x = mouse_position.x - tooltip_bounds.size.width - px(1.);
                if new_x >= Pixels::ZERO {
                    tooltip_bounds.origin.x = new_x;
                } else {
                    tooltip_bounds.origin.x = cmp::max(
                        Pixels::ZERO,
                        tooltip_bounds.origin.x - tooltip_bounds.right() - window_bounds.right(),
                    );
                }
            }

            if tooltip_bounds.bottom() > window_bounds.bottom() {
                let new_y = mouse_position.y - tooltip_bounds.size.height - px(1.);
                if new_y >= Pixels::ZERO {
                    tooltip_bounds.origin.y = new_y;
                } else {
                    tooltip_bounds.origin.y = cmp::max(
                        Pixels::ZERO,
                        tooltip_bounds.origin.y - tooltip_bounds.bottom() - window_bounds.bottom(),
                    );
                }
            }

            // It's possible for an element to have an active tooltip while not being painted (e.g.
            // via the `visible_on_hover` method). Since mouse listeners are not active in this
            // case, instead update the tooltip's visibility here.
            let is_visible =
                (tooltip_request.tooltip.check_visible_and_update)(tooltip_bounds, self, cx);
            if !is_visible {
                continue;
            }

            self.with_absolute_element_offset(tooltip_bounds.origin, |window| {
                element.prepaint(window, cx)
            });

            self.tooltip_bounds = Some(TooltipBounds {
                id: tooltip_request.id,
                bounds: tooltip_bounds,
            });
            return Some(element);
        }
        None
    }

    fn prepaint_deferred_draws(&mut self, cx: &mut App) {
        assert_eq!(self.element_id_stack.len(), 0);

        // Process deferred draws in multiple rounds to support nesting.
        // Each round processes all current deferred draws, which may push new ones.
        //
        // The draws are processed in place rather than being moved out of
        // `next_frame.deferred_draws`: `prepaint_index` snapshots that vector's
        // length, so any prepaint range recorded during a round (view caches,
        // nested deferred draws) must index the same vector `reuse_prepaint`
        // slices on the next frame. Moving the draws out and re-appending them
        // shifts the indices of nested draws, causing reused subtrees to graft
        // the wrong deferred draws and panic in the dispatch tree.
        let mut round_start = 0;
        let mut depth = 0;
        loop {
            let round_end = self.next_frame.deferred_draws.len();
            if round_start == round_end {
                break;
            }
            // Limit maximum nesting depth to prevent infinite loops.
            assert!(depth < 10, "Exceeded maximum (10) deferred depth");
            depth += 1;

            // Sort this round by priority.
            let mut traversal_order = (round_start..round_end).collect::<SmallVec<[usize; 8]>>();
            traversal_order.sort_by_key(|ix| self.next_frame.deferred_draws[*ix].priority);

            for deferred_draw_ix in traversal_order {
                let inherited_transform = mem::replace(
                    &mut self.element_scale,
                    self.next_frame.deferred_draws[deferred_draw_ix].transform,
                );
                let inherited_inert = self.inert_content_depth;
                let inherited_pointer_events = self.pointer_events_disabled_depth;
                let inherited_contexts = mem::replace(
                    &mut self.element_contexts,
                    self.next_frame.deferred_draws[deferred_draw_ix]
                        .element_contexts
                        .clone(),
                );
                let inherited_a11y_owners = mem::replace(
                    &mut self.a11y_owners,
                    self.next_frame.deferred_draws[deferred_draw_ix]
                        .a11y_owners
                        .clone(),
                );
                let inherited_masks = std::mem::replace(
                    &mut self.rounded_content_masks,
                    self.next_frame.deferred_draws[deferred_draw_ix]
                        .rounded_masks
                        .clone(),
                );
                self.inert_content_depth =
                    self.next_frame.deferred_draws[deferred_draw_ix].inert_content_depth;
                self.pointer_events_disabled_depth =
                    self.next_frame.deferred_draws[deferred_draw_ix].pointer_events_disabled_depth;
                let (
                    element,
                    parent_node,
                    current_view,
                    rem_size,
                    absolute_offset,
                    content_mask,
                    prepaint_range,
                ) = {
                    let deferred_draw = &mut self.next_frame.deferred_draws[deferred_draw_ix];
                    self.element_id_stack
                        .clone_from(&deferred_draw.element_id_stack);
                    self.text_style_stack
                        .clone_from(&deferred_draw.text_style_stack);
                    (
                        deferred_draw.element.take(),
                        deferred_draw.parent_node,
                        deferred_draw.current_view,
                        deferred_draw.rem_size,
                        deferred_draw.absolute_offset,
                        deferred_draw.content_mask,
                        deferred_draw.prepaint_range.clone(),
                    )
                };
                self.next_frame.dispatch_tree.set_active_node(parent_node);

                let a11y_parent_path = self.next_frame.deferred_draws[deferred_draw_ix]
                    .a11y_parent_path
                    .clone();
                let previous_a11y_parent = self.a11y.replace_parent_path(a11y_parent_path);
                let prepaint_start = self.prepaint_index();
                if let Some(mut element) = element {
                    self.with_rendered_view(current_view, |window| {
                        window.with_rem_size(Some(rem_size), |window| {
                            window.with_content_mask(content_mask, |window| {
                                window.with_absolute_element_offset(absolute_offset, |window| {
                                    element.prepaint(window, cx);
                                });
                            });
                        });
                    });
                    self.next_frame.deferred_draws[deferred_draw_ix].element = Some(element);
                } else {
                    self.reuse_prepaint(prepaint_range);
                }
                self.a11y.replace_parent_path(previous_a11y_parent);
                self.element_scale = inherited_transform;
                self.inert_content_depth = inherited_inert;
                self.pointer_events_disabled_depth = inherited_pointer_events;
                self.element_contexts = inherited_contexts;
                self.a11y_owners = inherited_a11y_owners;
                self.rounded_content_masks = inherited_masks;
                let prepaint_end = self.prepaint_index();
                self.next_frame.deferred_draws[deferred_draw_ix].prepaint_range =
                    prepaint_start..prepaint_end;
            }

            self.element_id_stack.clear();
            self.text_style_stack.clear();
            round_start = round_end;
        }
    }

    fn paint_deferred_draws(&mut self, cx: &mut App) {
        assert_eq!(self.element_id_stack.len(), 0);

        // Paint all deferred draws in priority order.
        // Since prepaint has already processed nested deferreds, we just paint them all.
        if self.next_frame.deferred_draws.len() == 0 {
            return;
        }

        let traversal_order = self.deferred_draw_traversal_order();
        let mut deferred_draws = mem::take(&mut self.next_frame.deferred_draws);
        for deferred_draw_ix in traversal_order {
            let mut deferred_draw = &mut deferred_draws[deferred_draw_ix];
            let inherited_transform =
                mem::replace(&mut self.element_scale, deferred_draw.transform);
            let inherited_inert = self.inert_content_depth;
            let inherited_pointer_events = self.pointer_events_disabled_depth;
            self.inert_content_depth = deferred_draw.inert_content_depth;
            self.pointer_events_disabled_depth = deferred_draw.pointer_events_disabled_depth;
            let inherited_contexts = mem::replace(
                &mut self.element_contexts,
                deferred_draw.element_contexts.clone(),
            );
            let inherited_a11y_owners =
                mem::replace(&mut self.a11y_owners, deferred_draw.a11y_owners.clone());
            self.element_id_stack
                .clone_from(&deferred_draw.element_id_stack);
            self.next_frame
                .dispatch_tree
                .set_active_node(deferred_draw.parent_node);

            let paint_start = self.paint_index();
            let content_mask = deferred_draw.content_mask;
            if let Some(element) = deferred_draw.element.as_mut() {
                self.with_rendered_view(deferred_draw.current_view, |window| {
                    window.with_content_mask(content_mask, |window| {
                        window.with_rem_size(Some(deferred_draw.rem_size), |window| {
                            window.paint_absolute_rounded_masks(
                                &deferred_draw.rounded_masks,
                                cx,
                                |window, cx| {
                                    element.paint(window, cx);
                                },
                            );
                        });
                    })
                })
            } else {
                self.reuse_paint(deferred_draw.paint_range.clone());
            }
            self.element_scale = inherited_transform;
            self.inert_content_depth = inherited_inert;
            self.pointer_events_disabled_depth = inherited_pointer_events;
            self.element_contexts = inherited_contexts;
            self.a11y_owners = inherited_a11y_owners;
            let paint_end = self.paint_index();
            deferred_draw.paint_range = paint_start..paint_end;
        }
        self.next_frame.deferred_draws = deferred_draws;
        self.element_id_stack.clear();
    }

    fn deferred_draw_traversal_order(&mut self) -> SmallVec<[usize; 8]> {
        let deferred_count = self.next_frame.deferred_draws.len();
        let mut parents = vec![None; deferred_count];
        for (parent, draw) in self.next_frame.deferred_draws.iter().enumerate() {
            // Each prepaint round appends only its directly deferred children.
            // Cached replay records their new indices in the same frame's range.
            let children = draw.prepaint_range.start.deferred_draws_index
                ..draw.prepaint_range.end.deferred_draws_index;
            assert!(
                children.end <= deferred_count,
                "deferred draw {parent} has child range {children:?} outside {deferred_count} draws"
            );
            for child in children {
                assert!(
                    child != parent && parents[child].replace(parent).is_none(),
                    "deferred draw {child} must have exactly one distinct parent"
                );
            }
        }
        let mut pending = (0..deferred_count).collect::<SmallVec<[_; 8]>>();
        pending.sort_by_key(|ix| self.next_frame.deferred_draws[*ix].priority);
        let mut painted = vec![false; deferred_count];
        let mut order = SmallVec::with_capacity(deferred_count);
        while !pending.is_empty() {
            // Explicit priorities order independent draws; descendants always paint
            // after their parent, including when their explicit priority is lower.
            let ready = pending
                .iter()
                .position(|ix| parents[*ix].is_none_or(|parent| painted[parent]))
                .expect("deferred draw parent relationships must be acyclic");
            let ix = pending.remove(ready);
            painted[ix] = true;
            order.push(ix);
        }
        order
    }

    pub(crate) fn prepaint_index(&self) -> PrepaintStateIndex {
        PrepaintStateIndex {
            a11y_node_index: self.a11y.prepaint_index(),
            a11y_owned_relation_index: self.a11y.owned_relation_index(),
            hitboxes_index: self.next_frame.hitboxes.len(),
            tooltips_index: self.next_frame.tooltip_requests.len(),
            deferred_draws_index: self.next_frame.deferred_draws.len(),
            dispatch_tree_index: self.next_frame.dispatch_tree.len(),
            accessed_element_states_index: self.next_frame.accessed_element_states.len(),
            line_layout_index: self.text_system.layout_index(),
        }
    }

    pub(crate) fn reuse_prepaint(&mut self, range: Range<PrepaintStateIndex>) {
        let a11y_rebase = (range.start.deferred_draws_index != range.end.deferred_draws_index)
            .then(|| {
                (
                    self.a11y.parent_path(),
                    self.a11y
                        .cached_node_ids(range.start.a11y_node_index..range.end.a11y_node_index),
                )
            });
        self.a11y.reuse_prepaint(
            range.start.a11y_node_index..range.end.a11y_node_index,
            self.focus,
        );
        self.a11y.reuse_owned_relations(
            range.start.a11y_owned_relation_index..range.end.a11y_owned_relation_index,
        );
        self.next_frame.hitboxes.extend(
            self.rendered_frame.hitboxes[range.start.hitboxes_index..range.end.hitboxes_index]
                .iter()
                .cloned(),
        );
        self.next_frame.tooltip_requests.extend(
            self.rendered_frame.tooltip_requests
                [range.start.tooltips_index..range.end.tooltips_index]
                .iter_mut()
                .map(|request| request.take()),
        );
        self.next_frame.accessed_element_states.extend(
            self.rendered_frame.accessed_element_states[range.start.accessed_element_states_index
                ..range.end.accessed_element_states_index]
                .iter()
                .map(|(id, type_id)| (id.clone(), *type_id)),
        );
        self.text_system
            .reuse_layouts(range.start.line_layout_index..range.end.line_layout_index);

        let reused_subtree = self.next_frame.dispatch_tree.reuse_subtree(
            range.start.dispatch_tree_index..range.end.dispatch_tree_index,
            &mut self.rendered_frame.dispatch_tree,
            self.focus,
        );

        if reused_subtree.contains_focus() {
            self.next_frame.focus = self.focus;
        }

        self.next_frame.deferred_draws.extend(
            self.rendered_frame.deferred_draws
                [range.start.deferred_draws_index..range.end.deferred_draws_index]
                .iter()
                .map(|deferred_draw| DeferredDraw {
                    transform: deferred_draw.transform,
                    rounded_masks: deferred_draw.rounded_masks.clone(),
                    inert_content_depth: deferred_draw.inert_content_depth,
                    pointer_events_disabled_depth: deferred_draw.pointer_events_disabled_depth,
                    current_view: deferred_draw.current_view,
                    parent_node: reused_subtree.refresh_node_id(deferred_draw.parent_node),
                    element_id_stack: deferred_draw.element_id_stack.clone(),
                    text_style_stack: deferred_draw.text_style_stack.clone(),
                    element_contexts: deferred_draw.element_contexts.clone(),
                    a11y_owners: deferred_draw.a11y_owners.clone(),
                    a11y_parent_path: {
                        let (parent, cached_nodes) = a11y_rebase
                            .as_ref()
                            .expect("replaying deferred draws has AX rebase metadata");
                        deferred_draw.a11y_parent_path.rebased(parent, cached_nodes)
                    },
                    content_mask: deferred_draw.content_mask,
                    rem_size: deferred_draw.rem_size,
                    priority: deferred_draw.priority,
                    element: None,
                    absolute_offset: deferred_draw.absolute_offset,
                    prepaint_range: deferred_draw.prepaint_range.clone(),
                    paint_range: deferred_draw.paint_range.clone(),
                }),
        );
    }

    pub(crate) fn paint_index(&self) -> PaintIndex {
        PaintIndex {
            scene_scope: self.next_frame.scene.paint_scope(),
            scene_index: self.next_frame.scene.len(),
            #[cfg(any(test, feature = "test-support"))]
            debug_bounds_index: self.next_frame.debug_bounds_records.len(),
            mouse_listeners_index: self.next_frame.mouse_listeners.len(),
            input_handlers_index: self.next_frame.input_handlers.len(),
            cursor_styles_index: self.next_frame.cursor_styles.len(),
            accessed_element_states_index: self.next_frame.accessed_element_states.len(),
            tab_handle_index: self.next_frame.tab_stops.paint_index(),
            line_layout_index: self.text_system.layout_index(),
        }
    }

    pub(crate) fn reuse_paint(&mut self, range: Range<PaintIndex>) {
        // Cached elements still exist in the frame even when their paint methods don't run.
        #[cfg(any(test, feature = "test-support"))]
        for (selector, bounds) in &self.rendered_frame.debug_bounds_records
            [range.start.debug_bounds_index..range.end.debug_bounds_index]
        {
            self.next_frame
                .record_debug_bounds(selector.clone(), *bounds);
        }
        self.next_frame.cursor_styles.extend(
            self.rendered_frame.cursor_styles
                [range.start.cursor_styles_index..range.end.cursor_styles_index]
                .iter()
                .cloned(),
        );
        self.next_frame.input_handlers.extend(
            self.rendered_frame.input_handlers
                [range.start.input_handlers_index..range.end.input_handlers_index]
                .iter_mut()
                .map(|handler| handler.take()),
        );
        self.next_frame.mouse_listeners.extend(
            self.rendered_frame.mouse_listeners
                [range.start.mouse_listeners_index..range.end.mouse_listeners_index]
                .iter_mut()
                .map(|listener| listener.take()),
        );
        self.next_frame.accessed_element_states.extend(
            self.rendered_frame.accessed_element_states[range.start.accessed_element_states_index
                ..range.end.accessed_element_states_index]
                .iter()
                .map(|(id, type_id)| (id.clone(), *type_id)),
        );
        self.next_frame.tab_stops.replay(
            &self.rendered_frame.tab_stops.insertion_history
                [range.start.tab_handle_index..range.end.tab_handle_index],
        );

        self.text_system
            .reuse_layouts(range.start.line_layout_index..range.end.line_layout_index);
        assert_eq!(range.start.scene_scope, range.end.scene_scope,
            "A cached paint range must begin and end in the same scene");
        let source = if range.start.scene_scope == self.rendered_frame.scene.paint_scope() {
            &self.rendered_frame.scene
        } else {
            self.rendered_frame.paint_scopes.get(&range.start.scene_scope)
                .expect("Cached paint scene must remain reachable in the rendered frame")
        };
        self.next_frame.scene.replay(
            range.start.scene_index..range.end.scene_index, source,
        );
    }

    /// Push a text style onto the stack, and call a function with that style active.
    /// Use [`Window::text_style`] to get the current, combined text style. This method
    /// should only be called as part of element drawing.
    pub fn with_text_style<F, R>(&mut self, style: Option<TextStyleRefinement>, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        self.invalidator.debug_assert_paint_or_prepaint();
        if let Some(style) = style {
            self.text_style_stack.push(style);
            let result = f(self);
            self.text_style_stack.pop();
            result
        } else {
            f(self)
        }
    }

    /// Updates the cursor style at the platform level. This method should only be called
    /// during the paint phase of element drawing.
    pub fn set_cursor_style(&mut self, style: CursorStyle, hitbox: &Hitbox) {
        self.invalidator.debug_assert_paint();
        self.next_frame.cursor_styles.push(CursorStyleRequest {
            hitbox_id: Some(hitbox.id),
            style,
        });
    }

    /// Updates the cursor style for the entire window at the platform level. A cursor
    /// style using this method will have precedence over any cursor style set using
    /// `set_cursor_style`. This method should only be called during the paint
    /// phase of element drawing.
    pub fn set_window_cursor_style(&mut self, style: CursorStyle) {
        self.invalidator.debug_assert_paint();
        self.next_frame.cursor_styles.push(CursorStyleRequest {
            hitbox_id: None,
            style,
        })
    }

    /// Sets a tooltip to be rendered for the upcoming frame. This method should only be called
    /// during the paint phase of element drawing.
    pub fn set_tooltip(&mut self, tooltip: AnyTooltip) -> TooltipId {
        self.invalidator.debug_assert_prepaint();
        let id = TooltipId(post_inc(&mut self.next_tooltip_id.0));
        self.next_frame
            .tooltip_requests
            .push(Some(TooltipRequest { id, tooltip }));
        id
    }

    /// Scales visual coordinates about `center` without changing layout.
    /// Use the same scope during prepaint and paint so hitboxes and rendering agree.
    pub fn with_element_scale<R>(
        &mut self,
        center: Point<Pixels>,
        factor: f32,
        draw: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.with_element_scale_xy(center, point(factor, factor), draw)
    }

    /// Scales each visual axis independently about `center`, without changing layout.
    /// Both factors must be finite and nonnegative. Use this scope in prepaint and paint.
    pub fn with_element_scale_xy<R>(
        &mut self,
        center: Point<Pixels>,
        factor: Point<f32>,
        draw: impl FnOnce(&mut Self) -> R,
    ) -> R {
        assert!(factor.x.is_finite() && factor.y.is_finite() && factor.x >= 0. && factor.y >= 0., "invalid visual scale");
        if factor == point(1., 1.) { return draw(self); }
        let previous = self.element_scale;
        self.element_scale.factor = point(previous.factor.x * factor.x, previous.factor.y * factor.y);
        self.element_scale.offset = previous.offset + point(
            center.x * ((1. - factor.x) * previous.factor.x),
            center.y * ((1. - factor.y) * previous.factor.y),
        );
        let result = draw(self);
        self.element_scale = previous;
        result
    }

    /// Translates visual coordinates without changing layout.
    /// Apply the same scope to prepaint and paint.
    pub fn with_element_translation<R>(
        &mut self,
        offset: Point<Pixels>,
        draw: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let previous = self.element_scale;
        self.element_scale.offset += point(offset.x * previous.factor.x, offset.y * previous.factor.y);
        let result = draw(self);
        self.element_scale = previous;
        result
    }

    fn insert_element_primitive(&mut self, primitive: impl Into<crate::Primitive>) {
        let mut primitive = primitive.into();
        if self.element_scale != crate::scene::ElementScale::IDENTITY {
            self.element_scale
                .primitive(&mut primitive, self.scale_factor());
        }
        self.next_frame.scene.insert_primitive_with_axis(primitive, self.element_scale.shape_axes());
    }

    /// Invoke the given function with the given content mask after intersecting it
    /// with the current mask. This method should only be called during element drawing.
    // This function is called in a highly recursive manner in editor
    // prepainting, make sure its inlined to reduce the stack burden
    #[inline]
    pub fn with_content_mask<R>(
        &mut self,
        mask: Option<ContentMask<Pixels>>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.invalidator.debug_assert_paint_or_prepaint();
        if let Some(mut mask) = mask {
            mask.bounds = self.element_scale.bounds(mask.bounds);
            let mask = mask.intersect(&self.content_mask());
            self.content_mask_stack.push(mask);
            let result = f(self);
            self.content_mask_stack.pop();
            result
        } else {
            f(self)
        }
    }

    pub(crate) fn with_rounded_content_mask<R>(
        &mut self,
        mask: Option<RoundedContentMask>,
        f: impl FnOnce(&mut Window) -> R,
    ) -> R {
        if let Some(mask) = mask {
            let mask = mask.transformed(self.element_scale);
            self.rounded_content_masks.push(mask);
            let result = f(self);
            self.rounded_content_masks.pop();
            result
        } else {
            f(self)
        }
    }

    pub(crate) fn paint_rounded_masks(
        &mut self,
        masks: &[RoundedContentMask],
        cx: &mut App,
        draw: impl FnOnce(&mut Window, &mut App),
    ) {
        let masks = masks
            .iter()
            .map(|mask| mask.transformed(self.element_scale))
            .collect::<Vec<_>>();
        self.paint_absolute_rounded_masks(&masks, cx, draw);
    }

    fn paint_absolute_rounded_masks(
        &mut self,
        masks: &[RoundedContentMask],
        cx: &mut App,
        draw: impl FnOnce(&mut Window, &mut App),
    ) {
        if let Some((mask, remaining)) = masks.split_first() {
            self.paint_alpha_mask(
                |window| window.paint_absolute_rounded_masks(remaining, cx, draw),
                |window| {
                    let transform = mem::replace(
                        &mut window.element_scale,
                        crate::scene::ElementScale::IDENTITY,
                    );
                    if mask.shape_axes.x > 0. && mask.shape_axes.y > 0. {
                        window.with_element_scale_xy(mask.bounds.origin, mask.shape_axes, |window| {
                            window.paint_quad(crate::quad(
                                Bounds::new(mask.bounds.origin, size(mask.bounds.size.width / mask.shape_axes.x,
                                    mask.bounds.size.height / mask.shape_axes.y)),
                                mask.radii, crate::white(), crate::Edges::default(),
                                crate::transparent_black(), crate::BorderStyle::default(),
                            ));
                        });
                    }
                    window.element_scale = transform;
                },
            )
            .expect("rounded overflow clipping requires alpha-mask rendering");
        } else {
            draw(self, cx);
        }
    }

    /// Starts an isolated paint stream while retaining the parent stream's identity.
    fn begin_paint_scene(&mut self) -> Scene {
        let scope = self.next_paint_scope;
        self.next_paint_scope = scope.checked_add(1).expect("Window paint scope identity exhausted");
        std::mem::replace(&mut self.next_frame.scene, Scene::with_paint_scope(scope))
    }

    /// Blends an isolated source group against the content already painted behind it.
    pub fn paint_blend(&mut self, mode: crate::BlendMode, draw: impl FnOnce(&mut Self)) {
        self.invalidator.debug_assert_paint();
        let text_mode = self
            .text_rendering_mode
            .replace(TextRenderingMode::Grayscale);
        let parent = self.begin_paint_scene();
        draw(self);
        let content = std::mem::replace(&mut self.next_frame.scene, parent);
        self.text_rendering_mode.set(text_mode);
        self.next_frame.scene.insert_blend(content, mode);
    }

    /// Paints two isolated groups and composites the content through the mask's alpha.
    ///
    /// Both closures use window coordinates and inherit the current rectangular clip.
    /// Call this during paint, with drawing commands in each closure.
    /// Returns an error on platforms without alpha-mask rendering.
    pub fn paint_alpha_mask(
        &mut self,
        content: impl FnOnce(&mut Self),
        mask: impl FnOnce(&mut Self),
    ) -> anyhow::Result<()> {
        self.invalidator.debug_assert_paint();
        anyhow::ensure!(
            cfg!(any(
                target_os = "macos",
                target_os = "linux",
                target_os = "freebsd",
                target_os = "windows"
            )),
            "alpha masks are unsupported by this platform renderer"
        );

        // Subpixel glyphs encode RGB coverage against an opaque backdrop.
        // Isolated groups require scalar alpha coverage against transparency.
        let text_mode = self
            .text_rendering_mode
            .replace(TextRenderingMode::Grayscale);
        let parent = self.begin_paint_scene();
        content(self);
        let content = self.begin_paint_scene();
        let opacity = std::mem::replace(&mut self.element_opacity, 1.0);
        mask(self);
        self.element_opacity = opacity;
        self.text_rendering_mode.set(text_mode);
        let mask = std::mem::replace(&mut self.next_frame.scene, parent);
        self.next_frame.scene.insert_alpha_mask(content, mask);
        Ok(())
    }

    /// Updates the global element offset relative to the current offset. This is used to implement
    /// scrolling. This method should only be called during the prepaint phase of element drawing.
    pub fn with_element_offset<R>(
        &mut self,
        offset: Point<Pixels>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.invalidator.debug_assert_prepaint();

        if offset.is_zero() {
            return f(self);
        };

        let abs_offset = self.element_offset() + offset;
        self.with_absolute_element_offset(abs_offset, f)
    }

    pub(crate) fn with_sticky_scrollport<R>(
        &mut self,
        bounds: Bounds<Pixels>,
        overflow: Point<crate::Overflow>,
        draw: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if matches!(overflow.x, crate::Overflow::Scroll | crate::Overflow::Hidden)
            || matches!(overflow.y, crate::Overflow::Scroll | crate::Overflow::Hidden)
        {
            let viewport = StickyScrollport(self.element_to_window(bounds));
            self.with_element_context(viewport, draw)
        } else {
            draw(self)
        }
    }

    pub(crate) fn is_sticky_layout(&mut self, layout_id: LayoutId) -> bool {
        self.layout_engine.as_ref().unwrap().is_sticky(layout_id)
    }

    pub(crate) fn sticky_layout_offset(&mut self, layout_id: LayoutId) -> Point<Pixels> {
        let scale = self.scale_factor();
        let Some((insets, mut containing)) = self.layout_engine.as_mut().unwrap()
            .sticky_geometry(layout_id, scale) else { return Point::default(); };
        let bounds = self.layout_bounds(layout_id);
        containing.origin += self.pixel_snap_point(self.element_offset());
        let viewport = self.element_context::<StickyScrollport>()
            .map(|port| port.0)
            .unwrap_or_else(|| Bounds::new(Point::default(), self.viewport_size()));
        let Some(viewport) = self.window_to_element(viewport) else {
            // A zero-scale subtree has no visible position to constrain.
            return Point::default();
        };
        let rem = self.rem_size();
        let inset = |length: crate::Length, size: Pixels| match length {
            crate::Length::Auto => None,
            crate::Length::Definite(length) => Some(length.to_pixels(size.into(), rem)),
        };
        point(
            sticky_axis_offset(bounds.left()..bounds.right(), containing.left()..containing.right(),
                viewport.left()..viewport.right(),
                (inset(insets.left, viewport.size.width), inset(insets.right, viewport.size.width))),
            sticky_axis_offset(bounds.top()..bounds.bottom(), containing.top()..containing.bottom(),
                viewport.top()..viewport.bottom(),
                (inset(insets.top, viewport.size.height), inset(insets.bottom, viewport.size.height))),
        )
    }

    /// Updates the global element offset based on the given offset. This is used to implement
    /// drag handles and other manual painting of elements. This method should only be called during
    /// the prepaint phase of element drawing.
    pub fn with_absolute_element_offset<R>(
        &mut self,
        offset: Point<Pixels>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.invalidator.debug_assert_prepaint();
        self.element_offset_stack.push(offset);
        let result = f(self);
        self.element_offset_stack.pop();
        result
    }

    /// Composites all content painted by `draw` as one translucent group.
    /// Unlike element opacity, overlapping children retain their original relative colors.
    pub fn with_group_opacity<R>(
        &mut self,
        opacity: Option<f32>,
        draw: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let opacity = opacity.unwrap_or(1.);
        if opacity == 1. {
            return draw(self);
        }
        let inherited = mem::replace(&mut self.element_opacity, 1.);
        let mut result = None;
        self.paint_alpha_mask(
            |window| result = Some(draw(window)),
            |window| {
                let transform = mem::replace(
                    &mut window.element_scale,
                    crate::scene::ElementScale::IDENTITY,
                );
                window.paint_quad(fill(
                    window.content_mask().bounds,
                    crate::white().opacity(opacity * inherited),
                ));
                window.element_scale = transform;
            },
        )
        .expect("group opacity requires alpha-mask rendering");
        self.element_opacity = inherited;
        result.expect("group opacity must draw its content once")
    }

    /// Multiplies opacity within a prepaint or paint scope.
    pub fn with_element_opacity<R>(
        &mut self,
        opacity: Option<f32>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.invalidator.debug_assert_paint_or_prepaint();

        let Some(opacity) = opacity else {
            return f(self);
        };

        let previous_opacity = self.element_opacity;
        self.element_opacity = previous_opacity * opacity;
        let result = f(self);
        self.element_opacity = previous_opacity;
        result
    }

    /// Perform prepaint on child elements in a "retryable" manner, so that any side effects
    /// of prepaints can be discarded before prepainting again. This is used to support autoscroll
    /// where we need to prepaint children to detect the autoscroll bounds, then adjust the
    /// element offset and prepaint again. See [`crate::List`] for an example. This method should only be
    /// called during the prepaint phase of element drawing.
    pub fn transact<T, U>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, U>) -> Result<T, U> {
        self.invalidator.debug_assert_prepaint();
        let index = self.prepaint_index();
        let a11y_checkpoint = self.a11y.checkpoint();
        let result = f(self);
        if result.is_err() {
            self.a11y.rollback(a11y_checkpoint);
            self.next_frame.hitboxes.truncate(index.hitboxes_index);
            self.next_frame
                .tooltip_requests
                .truncate(index.tooltips_index);
            self.next_frame
                .deferred_draws
                .truncate(index.deferred_draws_index);
            self.next_frame
                .dispatch_tree
                .truncate(index.dispatch_tree_index);
            self.next_frame
                .accessed_element_states
                .truncate(index.accessed_element_states_index);
            self.text_system.truncate_layouts(index.line_layout_index);
        } else {
            self.a11y.commit(a11y_checkpoint);
        }
        result
    }

    /// When you call this method during [`Element::prepaint`], containing elements will attempt to
    /// scroll to cause the specified bounds to become visible. When they decide to autoscroll, they will call
    /// [`Element::prepaint`] again with a new set of bounds. See [`crate::List`] for an example of an element
    /// that supports this method being called on the elements it contains. This method should only be
    /// called during the prepaint phase of element drawing.
    pub fn request_autoscroll(&mut self, bounds: Bounds<Pixels>) {
        self.invalidator.debug_assert_prepaint();
        self.requested_autoscroll = Some(bounds);
    }

    /// This method can be called from a containing element such as [`crate::List`] to support the autoscroll behavior
    /// described in [`Self::request_autoscroll`].
    pub fn take_autoscroll(&mut self) -> Option<Bounds<Pixels>> {
        self.invalidator.debug_assert_prepaint();
        self.requested_autoscroll.take()
    }

    /// Asynchronously load an asset, if the asset hasn't finished loading this will return None.
    /// Your view will be re-drawn once the asset has finished loading.
    ///
    /// Note that the multiple calls to this method will only result in one `Asset::load` call at a
    /// time.
    pub fn use_asset<A: Asset>(&mut self, source: &A::Source, cx: &mut App) -> Option<A::Output> {
        cx.asset_entry::<A>(source).use_by(self.current_view())
    }

    /// Asynchronously load an asset, if the asset hasn't finished loading or doesn't exist this will return None.
    /// Your view will not be re-drawn once the asset has finished loading.
    ///
    /// Note that the multiple calls to this method will only result in one `Asset::load` call at a
    /// time.
    pub fn get_asset<A: Asset>(&mut self, source: &A::Source, cx: &mut App) -> Option<A::Output> {
        cx.fetch_asset::<A>(source)
    }
    /// Obtain the current element offset. This method should only be called during the
    /// prepaint phase of element drawing.
    pub fn element_offset(&self) -> Point<Pixels> {
        self.invalidator.debug_assert_prepaint();
        self.element_offset_stack
            .last()
            .copied()
            .unwrap_or_default()
    }

    /// Obtain the current element opacity. This method should only be called during the
    /// prepaint phase of element drawing.
    #[inline]
    pub(crate) fn element_opacity(&self) -> f32 {
        self.invalidator.debug_assert_paint_or_prepaint();
        self.element_opacity
    }

    /// Obtain the current content mask. This method should only be called during element drawing.
    pub fn content_mask(&self) -> ContentMask<Pixels> {
        self.invalidator.debug_assert_paint_or_prepaint();
        self.content_mask_stack
            .last()
            .cloned()
            .unwrap_or_else(|| ContentMask {
                bounds: Bounds {
                    origin: Point::default(),
                    size: self.viewport_size,
                },
            })
    }

    /// Returns a shared value owned by this window, if one has been initialized.
    ///
    /// The returned handle does not borrow the window. A caller may release its
    /// own interior-state borrow and then invoke callbacks that access the same
    /// window state. Values remain owned until the window is dropped; external
    /// handles may keep them alive longer.
    pub fn window_state<T: 'static>(&self) -> Option<Rc<T>> {
        self.owned_states.get(&TypeId::of::<T>()).map(|state| {
            state.clone().downcast::<T>().unwrap_or_else(|_| {
                panic!(
                    "window state type map is inconsistent for {}",
                    std::any::type_name::<T>()
                )
            })
        })
    }

    /// Returns this window's value of T, initializing it exactly once.
    ///
    /// Initialization does not receive a window reference. State construction
    /// must finish before callbacks that use the window are installed or run.
    /// This value is independent of element IDs, rendered frames and other
    /// windows. For mutable state, initialize a `RefCell<T>` and release its
    /// borrow before invoking callbacks; the window does not borrow its contents.
    pub fn get_or_insert_window_state<T: 'static>(&mut self, init: impl FnOnce() -> T) -> Rc<T> {
        if let Some(state) = self.window_state::<T>() {
            return state;
        }
        let state = Rc::new(init());
        self.owned_states.insert(TypeId::of::<T>(), state.clone());
        state
    }

    /// Converts prepaint bounds to visual window coordinates in logical pixels.
    ///
    /// Pass bounds supplied to `Element::prepaint` or `layout_bounds`: their
    /// origin already includes scrolling and elastic offsets. These are not
    /// coordinates local to an element's box. This conversion applies the
    /// current visual scale and translation once, without applying the display
    /// scale factor. Call it in the element's prepaint context.
    pub fn element_to_window(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        self.invalidator.debug_assert_prepaint();
        self.element_scale.bounds(bounds)
    }

    /// Converts visual window bounds back into the current prepaint coordinates.
    ///
    /// Deferred drawing restores its captured transform. Convert window bounds
    /// in that restored context before using them for layout positioning, hit
    /// testing or painting; passing window bounds directly would apply the
    /// transform twice. Scroll and elastic offsets are already part of these
    /// coordinates and must not be added again. Returns `None` when the current
    /// scale is zero or non-finite, so no inverse exists; callers must explicitly
    /// omit drawing or positioning that requires an inverse in that case.
    pub fn window_to_element(&self, bounds: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
        self.invalidator.debug_assert_prepaint();
        let transform = self.element_scale;
        if transform.factor.x <= 0. || transform.factor.y <= 0.
            || !transform.factor.x.is_finite() || !transform.factor.y.is_finite() {
            return None;
        }
        Some(Bounds::new(
            point((bounds.origin.x - transform.offset.x) / transform.factor.x,
                (bounds.origin.y - transform.offset.y) / transform.factor.y),
            size(bounds.size.width / transform.factor.x, bounds.size.height / transform.factor.y),
        ))
    }

    /// Excludes a subtree from accessibility without disabling its input or paint.
    /// Cover request_layout, prepaint and paint when delegating to a child.
    /// The inherited scope follows cached views and deferred drawing.
    pub fn with_a11y_hidden_content<R>(&mut self, render: impl FnOnce(&mut Self) -> R) -> R {
        self.with_element_context(A11yHiddenContent, render)
    }

    pub(crate) fn is_a11y_content_hidden(&self) -> bool {
        self.element_context::<A11yHiddenContent>().is_some()
    }

    /// Binds an accessibility owner independently of rendering values and actions.
    /// Cover layout, prepaint and paint when delegating to a child. Ownership
    /// follows cached views and deferred drawing without retaining a view or window.
    pub fn with_a11y_owner<T: 'static, R>(
        &mut self,
        owner: SharedString,
        render: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.a11y_owners.0.push(A11yOwnerBinding {
            root_type: TypeId::of::<T>(),
            owner,
        });
        let result = render(self);
        self.a11y_owners.0.pop();
        result
    }

    /// Retains an owner's name-registration order for the lifetime of an entity.
    /// This does not retain live accessibility nodes, actions, input, or drawing.
    /// Current declarations reconcile removed parts when the owner is exposed again.
    pub fn retain_a11y_owner<T: 'static>(&mut self, owner: SharedString, lifetime: &Entity<T>) {
        self.a11y.retain_owner(owner, lifetime.downgrade().into());
    }

    /// Reads the nearest accessibility owner for the requested component root type.
    /// This identity is unrelated to drawing values or event dispatch ownership.
    pub fn a11y_owner<T: 'static>(&self) -> Option<&SharedString> {
        self.a11y_owners
            .0
            .iter()
            .rev()
            .find(|binding| binding.root_type == TypeId::of::<T>())
            .map(|binding| &binding.owner)
    }

    /// Reads the nearest ancestor's value of T during element rendering.
    /// Values are local to this window and the current element subtree; event
    /// handlers should capture the value they need while building the element.
    pub fn element_context<T: 'static>(&self) -> Option<&T> {
        self.element_contexts
            .0
            .iter()
            .rev()
            .find_map(|value| value.as_any().downcast_ref::<T>())
    }

    /// Provides a typed value to the closure's element subtree. A provider must
    /// cover layout, prepaint, and paint when its children use those phases.
    /// Equality is included in view-cache keys so changing a context invalidates
    /// cached descendants even when their entity has not been notified.
    pub fn with_element_context<T: PartialEq + 'static, R>(
        &mut self,
        value: T,
        render: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.element_contexts.0.push(Rc::new(value));
        let result = render(self);
        self.element_contexts.0.pop();
        result
    }

    /// Provide elements in the called function with a new namespace in which their identifiers must be unique.
    /// This can be used within a custom element to distinguish multiple sets of child elements.
    pub fn with_element_namespace<R>(
        &mut self,
        element_id: impl Into<ElementId>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.element_id_stack.push(element_id.into());
        let result = f(self);
        self.element_id_stack.pop();
        result
    }

    /// Use a piece of state that exists as long this element is being rendered in consecutive frames.
    pub fn use_keyed_state<S: 'static>(
        &mut self,
        key: impl Into<ElementId>,
        cx: &mut App,
        init: impl FnOnce(&mut Self, &mut Context<S>) -> S,
    ) -> Entity<S> {
        let current_view = self.current_view();
        self.with_global_id(key.into(), |global_id, window| {
            window.with_element_state(global_id, |state: Option<Entity<S>>, window| {
                if let Some(state) = state {
                    (state.clone(), state)
                } else {
                    let new_state = cx.new(|cx| init(window, cx));
                    Self::observe_keyed_state(&new_state, current_view, cx);
                    (new_state.clone(), new_state)
                }
            })
        })
    }

    /// Use a piece of state that exists as long this element is being rendered in consecutive frames, without needing to specify a key
    ///
    /// NOTE: This method uses the location of the caller to generate an ID for this state.
    ///       If this is not sufficient to identify your state (e.g. you're rendering a list item),
    ///       you can provide a custom ElementID using the `use_keyed_state` method.
    #[track_caller]
    pub fn use_state<S: 'static>(
        &mut self,
        cx: &mut App,
        init: impl FnOnce(&mut Self, &mut Context<S>) -> S,
    ) -> Entity<S> {
        self.use_keyed_state(
            ElementId::CodeLocation(*core::panic::Location::caller()),
            cx,
            init,
        )
    }

    /// Updates or initializes state for an element with the given id that lives across multiple
    /// frames. If an element with this ID existed in the rendered frame, its state will be passed
    /// to the given closure. The state returned by the closure will be stored so it can be referenced
    /// when drawing the next frame. This method should only be called as part of element drawing.
    #[inline(always)]
    pub fn with_element_state<S, R>(
        &mut self,
        global_id: &GlobalElementId,
        f: impl FnOnce(Option<S>, &mut Self) -> (R, S),
    ) -> R
    where
        S: 'static,
    {
        self.invalidator.debug_assert_paint_or_prepaint();

        let (key, state) = self.take_element_state(global_id, TypeId::of::<S>());

        if let Some(any) = state {
            let ElementStateBox {
                inner,
                #[cfg(debug_assertions)]
                type_name,
            } = any;
            // Using the extra inner option to avoid needing to reallocate a new box.
            let mut state_box = inner
                .downcast::<Option<S>>()
                .map_err(|_| {
                    #[cfg(debug_assertions)]
                    {
                        anyhow::anyhow!(
                            "invalid element state type for id, requested {:?}, actual: {:?}",
                            std::any::type_name::<S>(),
                            type_name
                        )
                    }

                    #[cfg(not(debug_assertions))]
                    {
                        anyhow::anyhow!(
                            "invalid element state type for id, requested {:?}",
                            std::any::type_name::<S>(),
                        )
                    }
                })
                .unwrap();

            let state = state_box.take().expect(
                "reentrant call to with_element_state for the same state type and element id",
            );
            let (result, state) = f(Some(state), self);
            state_box.replace(state);
            self.insert_element_state(
                key,
                ElementStateBox {
                    inner: state_box,
                    #[cfg(debug_assertions)]
                    type_name,
                },
            );
            result
        } else {
            let (result, state) = f(None, self);
            self.insert_element_state(
                key,
                ElementStateBox {
                    inner: Box::new(Some(state)),
                    #[cfg(debug_assertions)]
                    type_name: std::any::type_name::<S>(),
                },
            );
            result
        }
    }

    /// A variant of `with_element_state` that allows the element's id to be optional. This is a convenience
    /// method for elements where the element id may or may not be assigned. Prefer using `with_element_state`
    /// when the element is guaranteed to have an id.
    ///
    /// The first option means 'no ID provided'
    /// The second option means 'not yet initialized'
    pub fn with_optional_element_state<S, R>(
        &mut self,
        global_id: Option<&GlobalElementId>,
        f: impl FnOnce(Option<Option<S>>, &mut Self) -> (R, Option<S>),
    ) -> R
    where
        S: 'static,
    {
        self.invalidator.debug_assert_paint_or_prepaint();

        if let Some(global_id) = global_id {
            self.with_element_state(global_id, |state, cx| {
                let (result, state) = f(Some(state), cx);
                let state =
                    state.expect("you must return some state when you pass some element id");
                (result, state)
            })
        } else {
            let (result, state) = f(None, self);
            debug_assert!(
                state.is_none(),
                "you must not return an element state when passing None for the global id"
            );
            result
        }
    }

    /// Executes the given closure within the context of a tab group.
    #[inline]
    pub fn with_tab_group<R>(&mut self, index: Option<isize>, f: impl FnOnce(&mut Self) -> R) -> R {
        if let Some(index) = index {
            self.next_frame.tab_stops.begin_group(index);
            let result = f(self);
            self.next_frame.tab_stops.end_group();
            result
        } else {
            f(self)
        }
    }

    /// Defers the drawing of the given element, scheduling it to be painted on top of the currently-drawn tree
    /// at a later time. The `priority` parameter determines the drawing order relative to other deferred elements,
    /// with higher values being drawn on top.
    ///
    /// When `content_mask` is provided, the deferred element will be clipped to that region during
    /// both prepaint and paint. When `None`, no additional clipping is applied.
    ///
    /// This method should only be called as part of the prepaint phase of element drawing.
    pub fn defer_draw(
        &mut self,
        element: AnyElement,
        absolute_offset: Point<Pixels>,
        priority: usize,
        content_mask: Option<ContentMask<Pixels>>,
    ) {
        self.enqueue_deferred_draw(
            element,
            absolute_offset,
            priority,
            content_mask,
            self.rounded_content_masks.clone(),
        );
    }

    /// Defers an element with clipping limited to the window viewport.
    ///
    /// Ancestor rectangular and rounded clips are discarded, while the current
    /// visual transform, element context and dispatch parent are preserved.
    /// Window bounds used by the element must still be converted back through
    /// `window_to_element` in its restored prepaint context. Nothing is scheduled
    /// for a zero or non-finite scale, whose coordinate mapping has no inverse.
    pub fn defer_draw_to_viewport(
        &mut self,
        element: AnyElement,
        absolute_offset: Point<Pixels>,
        priority: usize,
    ) {
        self.invalidator.debug_assert_prepaint();
        let viewport = Bounds::new(Point::default(), self.viewport_size());
        let Some(bounds) = self.window_to_element(viewport) else {
            return;
        };
        self.enqueue_deferred_draw(
            element,
            absolute_offset,
            priority,
            Some(ContentMask { bounds }),
            Vec::new(),
        );
    }

    fn enqueue_deferred_draw(
        &mut self,
        element: AnyElement,
        absolute_offset: Point<Pixels>,
        priority: usize,
        content_mask: Option<ContentMask<Pixels>>,
        rounded_masks: Vec<RoundedContentMask>,
    ) {
        self.invalidator.debug_assert_prepaint();
        let parent_node = self.next_frame.dispatch_tree.active_node_id().unwrap();
        self.next_frame.deferred_draws.push(DeferredDraw {
            transform: self.element_scale,
            rounded_masks,
            inert_content_depth: self.inert_content_depth,
            pointer_events_disabled_depth: self.pointer_events_disabled_depth,
            current_view: self.current_view(),
            parent_node,
            element_id_stack: self.element_id_stack.clone(),
            text_style_stack: self.text_style_stack.clone(),
            element_contexts: self.element_contexts.clone(),
            a11y_owners: self.a11y_owners.clone(),
            a11y_parent_path: self.a11y.parent_path(),
            content_mask,
            rem_size: self.rem_size(),
            priority,
            element: Some(element),
            absolute_offset,
            prepaint_range: PrepaintStateIndex::default()..PrepaintStateIndex::default(),
            paint_range: PaintIndex::default()..PaintIndex::default(),
        });
    }

    /// Clips element-space paint bounds against the current window-space content mask.
    pub(crate) fn clipped_paint_bounds(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        self.invalidator.debug_assert_paint();
        self.element_scale.bounds(bounds).intersect(&self.content_mask().bounds)
    }

    /// Creates a new painting layer for the specified bounds. A "layer" is a batch
    /// of geometry that are non-overlapping and have the same draw order. This is typically used
    /// for performance reasons.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_layer<R>(&mut self, bounds: Bounds<Pixels>, f: impl FnOnce(&mut Self) -> R) -> R {
        self.invalidator.debug_assert_paint();

        let clipped_bounds = self.clipped_paint_bounds(bounds);
        if !clipped_bounds.is_empty() {
            self.next_frame
                .scene
                .push_layer(self.cover_bounds(clipped_bounds));
        }

        let result = f(self);

        if !clipped_bounds.is_empty() {
            self.next_frame.scene.pop_layer();
        }

        result
    }

    fn spread_shadow_corner_radii(corners: Corners<Pixels>, spread: Pixels) -> Corners<Pixels> {
        corners.map(|radius| {
            // CSS preserves sharp corners and smoothly adjusts radii smaller than the spread.
            let adjustment = if spread > *radius {
                let ratio = *radius / spread;
                spread * (1. + (ratio - 1.).powi(3))
            } else {
                spread
            };
            (*radius + adjustment).max(Pixels::ZERO)
        })
    }

    /// Paint the drop (non-inset) shadows from `shadows` into the scene at the current
    /// z-index. Inset shadows are skipped; paint those with [`Self::paint_inset_shadows`]
    /// after the element's background so they layer on top of the fill.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_drop_shadows(
        &mut self,
        bounds: Bounds<Pixels>,
        corner_radii: Corners<Pixels>,
        shadows: &[BoxShadow],
    ) {
        self.invalidator.debug_assert_paint();

        let scale_factor = self.scale_factor();
        let content_mask = self.snapped_content_mask();
        let opacity = self.element_opacity();
        let element_bounds = self.cover_bounds(bounds);
        let element_corner_radii = corner_radii.scale(scale_factor);
        for shadow in shadows {
            if shadow.inset {
                continue;
            }
            let shadow_bounds = (bounds + shadow.offset).dilate(shadow.spread_radius);
            self.insert_element_primitive(Shadow {
                order: 0,
                blur_radius: shadow.blur_radius.scale(scale_factor),
                bounds: self.cover_bounds(shadow_bounds),
                content_mask,
                corner_radii: Self::spread_shadow_corner_radii(corner_radii, shadow.spread_radius)
                    .scale(scale_factor),
                color: shadow.color.opacity(opacity),
                element_bounds,
                element_corner_radii,
                inset: 0,
                pad: 0,
            });
        }
    }

    /// Paint the inset shadows from `shadows` into the scene at the current z-index. Should
    /// be called after the element's background so the shadow layers on top of the fill.
    /// Drop shadows are skipped; paint those with [`Self::paint_drop_shadows`] before the background.
    pub fn paint_inset_shadows(
        &mut self,
        bounds: Bounds<Pixels>,
        corner_radii: Corners<Pixels>,
        shadows: &[BoxShadow],
    ) {
        self.invalidator.debug_assert_paint();

        let scale_factor = self.scale_factor();
        let content_mask = self.snapped_content_mask();
        let opacity = self.element_opacity();
        let element_bounds = self.cover_bounds(bounds);
        let element_corner_radii = corner_radii.scale(scale_factor);
        for shadow in shadows {
            if !shadow.inset {
                continue;
            }
            let hole = (bounds + shadow.offset).dilate(-shadow.spread_radius);
            let hole_corner_radii =
                Self::spread_shadow_corner_radii(corner_radii, -shadow.spread_radius);
            self.insert_element_primitive(Shadow {
                order: 0,
                blur_radius: shadow.blur_radius.scale(scale_factor),
                bounds: self.cover_bounds(hole),
                content_mask,
                corner_radii: hole_corner_radii.scale(scale_factor),
                color: shadow.color.opacity(opacity),
                element_bounds,
                element_corner_radii,
                inset: 1,
                pad: 0,
            });
        }
    }

    /// Paints a within-window backdrop blur over content already painted below `bounds`.
    ///
    /// Content painted after this call is composited above the blur. Callers should paint a
    /// translucent surface tint after the blur so unsupported renderers retain a usable fallback.
    /// This method must only be called during the paint phase.
    pub fn paint_backdrop_blur(
        &mut self,
        bounds: Bounds<Pixels>,
        corner_radii: Corners<Pixels>,
        blur_radius: Pixels,
    ) {
        self.invalidator.debug_assert_paint();
        let scale_factor = self.scale_factor();
        let content_mask = self.content_mask().scale(scale_factor);
        let scaled_bounds = bounds.scale(scale_factor);
        let scaled_corner_radii = corner_radii.scale(scale_factor);
        self.insert_element_primitive(Shadow {
            order: 0,
            blur_radius: ScaledPixels(0.0),
            bounds: scaled_bounds,
            corner_radii: scaled_corner_radii,
            content_mask,
            color: transparent_black(),
            element_bounds: scaled_bounds,
            element_corner_radii: scaled_corner_radii,
            inset: 0,
            pad: 0,
        });
        let mut blur = BackdropBlur {
            order: 0,
            blur_radius: blur_radius.scale(scale_factor),
            bounds: scaled_bounds,
            content_mask,
            corner_radii: scaled_corner_radii,
        };
        self.element_scale.blur(&mut blur, scale_factor);
        self.next_frame.scene.insert_backdrop_blur_with_axis(blur, self.element_scale.shape_axes());
    }

    fn largest_border_interior(quad: &Quad) -> Bounds<ScaledPixels> {
        let radii = &quad.corner_radii;
        let widths = &quad.border_widths;
        let edge_radii = Edges {
            top: radii.top_left.max(radii.top_right),
            right: radii.top_right.max(radii.bottom_right),
            bottom: radii.bottom_left.max(radii.bottom_right),
            left: radii.top_left.max(radii.bottom_left),
        };

        let antialias_inset = point(ScaledPixels(1.0), ScaledPixels(1.0));
        let inset_bounds = |top_left_inset, bottom_right_inset| {
            Bounds::from_corners(
                quad.bounds.origin + top_left_inset + antialias_inset,
                quad.bounds.bottom_right() - bottom_right_inset - antialias_inset,
            )
        };

        // Rounded corners need only be excluded on one axis. Either candidate
        // is empty of border pixels, so use the larger interior.
        let horizontal_band = inset_bounds(
            point(widths.left, widths.top.max(edge_radii.top)),
            point(widths.right, widths.bottom.max(edge_radii.bottom)),
        );
        let vertical_band = inset_bounds(
            point(widths.left.max(edge_radii.left), widths.top),
            point(widths.right.max(edge_radii.right), widths.bottom),
        );

        let area = |bounds: &Bounds<ScaledPixels>| {
            bounds.size.width.0.max(0.) * bounds.size.height.0.max(0.)
        };
        if area(&horizontal_band) >= area(&vertical_band) {
            horizontal_band
        } else {
            vertical_band
        }
    }

    /// Paint one or more quads into the scene for the next frame at the current stacking context.
    /// Quads are colored rectangular regions with an optional background, border, and corner radius.
    /// see [`fill`], [`outline`], and [`quad`] to construct this type.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    ///
    /// Note that the `quad.corner_radii` are allowed to exceed the bounds, creating sharp corners
    /// where the circular arcs meet. This will not display well when combined with dashed borders.
    /// Use `Corners::clamp_radii_for_quad_size` if the radii should fit within the bounds.
    pub fn paint_quad(&mut self, quad: PaintQuad) {
        self.invalidator.debug_assert_paint();

        let opacity = self.element_opacity();
        let snapped_bounds = self.snap_bounds(quad.bounds);
        let snapped_border_widths = self.snap_border_widths(quad.border_widths);
        let quad = Quad {
            order: 0,
            bounds: snapped_bounds,
            content_mask: self.snapped_content_mask(),
            background: quad.background.opacity(opacity),
            border_color: quad.border_color.opacity(opacity),
            corner_radii: quad.corner_radii.scale(self.scale_factor()),
            border_widths: snapped_border_widths,
            border_style: quad.border_style,
            background_clip: quad.background_clip,
            pad: [0; 3],
        };

        if !quad.background.is_transparent() {
            self.insert_element_primitive(quad);
            return;
        }

        // Splitting a border-only quad around its empty interior avoids shading
        // every transparent pixel inside large outlines.
        let outer_bounds = quad.bounds;
        let inner_bounds = Self::largest_border_interior(&quad);

        if inner_bounds.is_empty() {
            self.insert_element_primitive(quad);
            return;
        }

        let strips = [
            // Top
            Bounds::from_corners(
                outer_bounds.origin,
                point(outer_bounds.right(), inner_bounds.top()),
            ),
            // Bottom
            Bounds::from_corners(
                point(outer_bounds.left(), inner_bounds.bottom()),
                outer_bounds.bottom_right(),
            ),
            // Left
            Bounds::from_corners(
                point(outer_bounds.left(), inner_bounds.top()),
                inner_bounds.bottom_left(),
            ),
            // Right
            Bounds::from_corners(
                inner_bounds.top_right(),
                point(outer_bounds.right(), inner_bounds.bottom()),
            ),
        ];

        for mut strip in strips {
            // The quad is transformed on insertion; its clipping strips must
            // use the same visual coordinates before intersecting the mask.
            self.element_scale
                .scale_bounds(&mut strip, self.scale_factor());
            let content_mask_bounds = quad.content_mask.bounds.intersect(&strip);
            if !content_mask_bounds.is_empty() {
                self.insert_element_primitive(Quad {
                    content_mask: ContentMask {
                        bounds: content_mask_bounds,
                    },
                    ..quad
                });
            }
        }
    }

    /// Paint the given `Path` into the scene for the next frame at the current z-index.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_path(&mut self, mut path: Path<Pixels>, color: impl Into<Background>) {
        self.invalidator.debug_assert_paint();

        let scale_factor = self.scale_factor();
        let content_mask = self.content_mask();
        let opacity = self.element_opacity();
        path.content_mask = content_mask;
        let color: Background = color.into();
        path.color = color.opacity(opacity);
        self.insert_element_primitive(path.scale(scale_factor));
    }

    /// Paint an underline into the scene for the next frame at the current z-index.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_underline(
        &mut self,
        origin: Point<Pixels>,
        width: Pixels,
        style: &UnderlineStyle,
    ) {
        self.invalidator.debug_assert_paint();
        let underline = self.underline(origin, width, style);
        self.insert_element_primitive(underline);
    }

    /// Paint a strikethrough into the scene for the next frame at the current z-index.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_strikethrough(
        &mut self,
        origin: Point<Pixels>,
        width: Pixels,
        style: &StrikethroughStyle,
    ) {
        self.invalidator.debug_assert_paint();

        let scale_factor = self.scale_factor();
        let height = style.thickness;
        let bounds = Bounds {
            origin: origin.map(|c| ScaledPixels(round_to_device_pixel(c.0, scale_factor))),
            size: size(self.snap_stroke(width), self.snap_stroke(height)),
        };
        let opacity = self.element_opacity();

        self.insert_element_primitive(Underline {
            order: 0,
            pad: 0,
            bounds,
            content_mask: self.snapped_content_mask(),
            thickness: self.snap_stroke(style.thickness),
            color: style.color.unwrap_or_default().opacity(opacity),
            wavy: false.into(),
        });
    }

    /// Paints a monochrome (non-emoji) glyph into the scene for the next frame at the current z-index.
    ///
    /// The y component of the origin is the baseline of the glyph.
    /// You should generally prefer to use the [`ShapedLine::paint`](crate::ShapedLine::paint) or
    /// [`WrappedLine::paint`](crate::WrappedLine::paint) methods in the [`TextSystem`](crate::TextSystem).
    /// This method is only useful if you need to paint a single glyph that has already been shaped.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_glyph(
        &mut self,
        origin: Point<Pixels>,
        font_id: FontId,
        glyph_id: GlyphId,
        font_size: Pixels,
        color: Hsla,
    ) -> Result<()> {
        self.invalidator.debug_assert_paint();

        let element_opacity = self.element_opacity();
        let scale_factor = self.scale_factor();
        let glyph_origin = origin.scale(scale_factor);

        let quantized_origin = Point::new(
            round_half_toward_zero(glyph_origin.x.0 * SUBPIXEL_VARIANTS_X as f32)
                / SUBPIXEL_VARIANTS_X as f32,
            round_half_toward_zero(glyph_origin.y.0 * SUBPIXEL_VARIANTS_Y as f32)
                / SUBPIXEL_VARIANTS_Y as f32,
        );
        let subpixel_variant = Point::new(
            (quantized_origin.x.fract() * SUBPIXEL_VARIANTS_X as f32) as u8,
            (quantized_origin.y.fract() * SUBPIXEL_VARIANTS_Y as f32) as u8,
        );
        let integer_origin = quantized_origin.map(|c| ScaledPixels(c.trunc()));
        let subpixel_rendering = self.element_scale == crate::scene::ElementScale::IDENTITY
            && self.should_use_subpixel_rendering(font_id, font_size);
        let dilation = self.text_system().glyph_dilation_for_color(color);
        let params = RenderGlyphParams {
            font_id,
            glyph_id,
            font_size,
            subpixel_variant,
            scale_factor,
            is_emoji: false,
            subpixel_rendering,
            dilation,
        };

        let raster_bounds = self.text_system().raster_bounds(&params)?;
        if !raster_bounds.is_zero() {
            let tile = self
                .sprite_atlas
                .get_or_insert_with(params.clone().into(), &mut || {
                    let (size, bytes) = self.text_system().rasterize_glyph(&params)?;
                    Ok(Some((size, Cow::Owned(bytes))))
                })?
                .expect("Callback above only errors or returns Some");
            let bounds = Bounds {
                origin: integer_origin + raster_bounds.origin.map(Into::into),
                size: tile.bounds.size.map(Into::into),
            };
            let content_mask = self.snapped_content_mask();

            if subpixel_rendering {
                self.insert_element_primitive(SubpixelSprite {
                    order: 0,
                    pad: 0,
                    bounds,
                    content_mask,
                    color: color.opacity(element_opacity),
                    tile,
                    transformation: TransformationMatrix::unit(),
                });
            } else {
                self.insert_element_primitive(MonochromeSprite {
                    order: 0,
                    pad: 0,
                    bounds,
                    content_mask,
                    color: color.opacity(element_opacity),
                    tile,
                    transformation: TransformationMatrix::unit(),
                });
            }
        }
        Ok(())
    }

    fn should_use_subpixel_rendering(&self, font_id: FontId, font_size: Pixels) -> bool {
        if self.platform_window.background_appearance() != WindowBackgroundAppearance::Opaque {
            return false;
        }

        if !self.platform_window.is_subpixel_rendering_supported() {
            return false;
        }

        let mode = match self.text_rendering_mode.get() {
            TextRenderingMode::PlatformDefault => self
                .text_system()
                .recommended_rendering_mode(font_id, font_size),
            mode => mode,
        };

        mode == TextRenderingMode::Subpixel
    }

    /// Paints an emoji glyph into the scene for the next frame at the current z-index.
    ///
    /// The y component of the origin is the baseline of the glyph.
    /// You should generally prefer to use the [`ShapedLine::paint`](crate::ShapedLine::paint) or
    /// [`WrappedLine::paint`](crate::WrappedLine::paint) methods in the [`TextSystem`](crate::TextSystem).
    /// This method is only useful if you need to paint a single emoji that has already been shaped.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_emoji(
        &mut self,
        origin: Point<Pixels>,
        font_id: FontId,
        glyph_id: GlyphId,
        font_size: Pixels,
    ) -> Result<()> {
        self.invalidator.debug_assert_paint();

        let scale_factor = self.scale_factor();
        let glyph_origin = origin.scale(scale_factor);
        let integer_origin = glyph_origin.map(|c| ScaledPixels(round_half_toward_zero(c.0)));
        let params = RenderGlyphParams {
            font_id,
            glyph_id,
            font_size,
            subpixel_variant: Default::default(),
            scale_factor,
            is_emoji: true,
            subpixel_rendering: false,
            dilation: 0,
        };

        let raster_bounds = self.text_system().raster_bounds(&params)?;
        if !raster_bounds.is_zero() {
            let tile = self
                .sprite_atlas
                .get_or_insert_with(params.clone().into(), &mut || {
                    let (size, bytes) = self.text_system().rasterize_glyph(&params)?;
                    Ok(Some((size, Cow::Owned(bytes))))
                })?
                .expect("Callback above only errors or returns Some");

            let bounds = Bounds {
                origin: integer_origin + raster_bounds.origin.map(Into::into),
                size: tile.bounds.size.map(Into::into),
            };
            let content_mask = self.snapped_content_mask();
            let opacity = self.element_opacity();

            self.insert_element_primitive(PolychromeSprite {
                order: 0,
                pad: 0,
                grayscale: false.into(),
                bounds,
                corner_radii: Default::default(),
                content_mask,
                tile,
                opacity,
            });
        }
        Ok(())
    }

    /// Paint a monochrome SVG into the scene for the next frame at the current stacking context.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn paint_svg(
        &mut self,
        bounds: Bounds<Pixels>,
        path: SharedString,
        data: Option<&[u8]>,
        transformation: TransformationMatrix,
        color: Hsla,
        cx: &App,
    ) -> Result<()> {
        self.paint_svg_with_stroke(bounds, path, data, transformation, color, None, cx)
    }

    /// Paints an SVG with an optional stroke width in its viewBox coordinate space.
    pub fn paint_svg_with_stroke(
        &mut self,
        bounds: Bounds<Pixels>,
        path: SharedString,
        mut data: Option<&[u8]>,
        transformation: TransformationMatrix,
        color: Hsla,
        stroke_width: Option<f32>,
        cx: &App,
    ) -> Result<()> {
        anyhow::ensure!(
            stroke_width.is_none_or(|width| width.is_finite() && width >= 0.),
            "SVG stroke width must be finite and nonnegative: {stroke_width:?}"
        );
        self.invalidator.debug_assert_paint();

        let element_opacity = self.element_opacity();
        let bounds = self.snap_bounds(bounds);

        let params = RenderSvgParams {
            path,
            stroke_width: stroke_width.map(crate::SvgStrokeWidth::new),
            size: bounds.size.map(|pixels| {
                DevicePixels::from((pixels.0 * SMOOTH_SVG_SCALE_FACTOR).ceil() as i32)
            }),
        };

        let Some(tile) =
            self.sprite_atlas
                .get_or_insert_with(params.clone().into(), &mut || {
                    let Some((size, bytes)) = cx.svg_renderer.render_alpha_mask(&params, data)?
                    else {
                        return Ok(None);
                    };
                    Ok(Some((size, Cow::Owned(bytes))))
                })?
        else {
            return Ok(());
        };
        let content_mask = self.snapped_content_mask();
        let svg_bounds = Bounds {
            origin: bounds.center()
                - Point::new(
                    ScaledPixels(tile.bounds.size.width.0 as f32 / SMOOTH_SVG_SCALE_FACTOR / 2.),
                    ScaledPixels(tile.bounds.size.height.0 as f32 / SMOOTH_SVG_SCALE_FACTOR / 2.),
                ),
            size: tile
                .bounds
                .size
                .map(|value| ScaledPixels(value.0 as f32 / SMOOTH_SVG_SCALE_FACTOR)),
        };
        let final_bounds = svg_bounds
            .map_origin(|value| ScaledPixels(round_half_toward_zero(value.0)))
            .map_size(|size| size.ceil());

        self.insert_element_primitive(MonochromeSprite {
            order: 0,
            pad: 0,
            bounds: final_bounds,
            content_mask,
            color: color.opacity(element_opacity),
            tile,
            transformation,
        });

        Ok(())
    }

    /// Paints a stroke-only SVG with an optional arc-length reveal. Progress never enters the atlas key.
    pub fn paint_svg_with_stroke_progress(
        &mut self,
        bounds: Bounds<Pixels>,
        path: SharedString,
        data: Option<&[u8]>,
        transformation: TransformationMatrix,
        color: Hsla,
        stroke_width: Option<f32>,
        progress: Option<f32>,
        direction: crate::SvgStrokeDirection,
        cx: &App,
    ) -> Result<()> {
        let Some(progress) = progress else {
            return self.paint_svg_with_stroke(
                bounds,
                path,
                data,
                transformation,
                color,
                stroke_width,
                cx,
            );
        };
        anyhow::ensure!(
            progress.is_finite() && (0. ..=1.).contains(&progress),
            "SVG stroke_progress must be between zero and one for {path}: {progress}"
        );
        anyhow::ensure!(
            stroke_width.is_none_or(|width| width.is_finite() && width >= 0.),
            "invalid SVG stroke width for {path}: {stroke_width:?}"
        );
        self.invalidator.debug_assert_paint();
        let document = cx.svg_renderer.stroke_document(&path, data)?;
        let device_scale = self.scale_factor();
        let snapped = self.snap_bounds(bounds);
        let bounds = Bounds::new(
            snapped.origin.map(|value| px(value.0 / device_scale)),
            snapped.size.map(|value| px(value.0 / device_scale)),
        );
        for (geometry, opacity) in document
            .paths(
                bounds,
                progress,
                direction,
                stroke_width,
                transformation,
                device_scale,
            )
            .map_err(|error| {
                anyhow::anyhow!("SVG stroke_progress geometry failed for {path}: {error}")
            })?
        {
            self.paint_path(geometry, color.opacity(opacity));
        }
        Ok(())
    }

    /// Paint an image into the scene for the next frame at the current z-index.
    /// This method will panic if the frame_index is not valid
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    /// Paint an image into `bounds`, positioning and scaling it according to `image_bounds`.
    ///
    /// The visible region rendered is `bounds.intersect(&image_bounds)`, with `corner_radii`
    /// applied to `bounds`.
    pub fn paint_image(
        &mut self,
        bounds: Bounds<Pixels>,
        image_bounds: Bounds<Pixels>,
        corner_radii: Corners<Pixels>,
        data: Arc<RenderImage>,
        frame_index: usize,
        grayscale: bool,
    ) -> Result<()> {
        self.invalidator.debug_assert_paint();

        let visible_bounds = bounds.intersect(&image_bounds);
        if visible_bounds.size.width <= Pixels::ZERO || visible_bounds.size.height <= Pixels::ZERO {
            return Ok(());
        }
        if image_bounds.size.width <= Pixels::ZERO || image_bounds.size.height <= Pixels::ZERO {
            return Ok(());
        }

        let params = RenderImageParams {
            image_id: data.id,
            frame_index,
        };

        let tile = self
            .sprite_atlas
            .get_or_insert_with(params.into(), &mut || {
                Ok(Some((
                    data.size(frame_index),
                    Cow::Borrowed(
                        data.as_bytes(frame_index)
                            .expect("It's the caller's job to pass a valid frame index"),
                    ),
                )))
            })?
            .expect("Callback above only returns Some");

        let visible_bounds_snapped = self.snap_bounds(visible_bounds);

        let sub_tile = if visible_bounds == image_bounds {
            tile
        } else {
            let x_offset_ratio =
                (visible_bounds.origin.x - image_bounds.origin.x) / image_bounds.size.width;
            let y_offset_ratio =
                (visible_bounds.origin.y - image_bounds.origin.y) / image_bounds.size.height;
            let width_ratio = visible_bounds.size.width / image_bounds.size.width;
            let height_ratio = visible_bounds.size.height / image_bounds.size.height;

            let tile_origin_x = tile.bounds.origin.x.0;
            let tile_origin_y = tile.bounds.origin.y.0;
            let tile_width = tile.bounds.size.width.0;
            let tile_height = tile.bounds.size.height.0;

            let sub_origin_x = tile_origin_x + (x_offset_ratio * tile_width as f32).round() as i32;
            let sub_origin_y = tile_origin_y + (y_offset_ratio * tile_height as f32).round() as i32;
            let sub_width = (width_ratio * tile_width as f32).round() as i32;
            let sub_height = (height_ratio * tile_height as f32).round() as i32;

            let max_x = tile_origin_x + tile_width;
            let max_y = tile_origin_y + tile_height;

            let clamped_origin_x = sub_origin_x.clamp(tile_origin_x, max_x);
            let clamped_origin_y = sub_origin_y.clamp(tile_origin_y, max_y);
            let clamped_width = sub_width.min(max_x - clamped_origin_x).max(0);
            let clamped_height = sub_height.min(max_y - clamped_origin_y).max(0);

            AtlasTile {
                bounds: Bounds {
                    origin: point(
                        DevicePixels(clamped_origin_x),
                        DevicePixels(clamped_origin_y),
                    ),
                    size: size(DevicePixels(clamped_width), DevicePixels(clamped_height)),
                },
                ..tile
            }
        };

        let content_mask = self.snapped_content_mask();
        let corner_radii = corner_radii
            .clamp_radii_for_quad_size(visible_bounds.size)
            .scale(self.scale_factor());
        let opacity = self.element_opacity();

        self.insert_element_primitive(PolychromeSprite {
            order: 0,
            pad: 0,
            grayscale: grayscale.into(),
            bounds: visible_bounds_snapped,
            content_mask,
            corner_radii,
            tile: sub_tile,
            opacity,
        });
        Ok(())
    }

    /// Paint a surface into the scene for the next frame at the current z-index.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub fn paint_surface(
        &mut self,
        bounds: Bounds<Pixels>,
        image_buffer: CFRetained<CVPixelBuffer>,
    ) {
        use crate::PaintSurface;

        self.invalidator.debug_assert_paint();

        let bounds = self.snap_bounds(bounds);
        let content_mask = self.snapped_content_mask();
        self.insert_element_primitive(PaintSurface {
            order: 0,
            bounds,
            content_mask,
            image_buffer,
        });
    }

    /// Removes an image from the sprite atlas.
    pub fn drop_image(&mut self, data: Arc<RenderImage>) -> Result<()> {
        for frame_index in 0..data.frame_count() {
            let params = RenderImageParams {
                image_id: data.id,
                frame_index,
            };

            self.sprite_atlas.remove(&params.clone().into());
        }

        Ok(())
    }

    /// Returns whether every frame of an image is present in the sprite atlas.
    #[cfg(any(test, feature = "test-support"))]
    pub fn has_image_atlas_entry(&self, data: &RenderImage) -> bool {
        data.frame_count() > 0
            && (0..data.frame_count()).all(|frame_index| {
                self.sprite_atlas.contains(
                    &RenderImageParams {
                        image_id: data.id,
                        frame_index,
                    }
                    .into(),
                )
            })
    }

    pub(crate) fn register_intrinsic_container_query(
        &mut self,
        layout: LayoutId,
        breakpoint: Pixels,
        narrow: LayoutId,
        wide: LayoutId,
        selected: Rc<Cell<bool>>,
    ) {
        self.layout_engine.as_mut().expect("Layout engine available during request_layout")
            .register_intrinsic_container_query(layout, breakpoint, narrow, wide, selected);
    }

    /// Adds a styled node and its children to the current frame's layout tree.
    /// Call during request_layout or prepaint, before computing the containing layout.
    #[must_use]
    pub fn request_layout(
        &mut self,
        style: Style,
        children: impl IntoIterator<Item = LayoutId>,
        cx: &mut App,
    ) -> LayoutId {
        self.invalidator.debug_assert_prepaint();

        cx.layout_id_buffer.clear();
        cx.layout_id_buffer.extend(children);
        let rem_size = self.rem_size();
        let scale_factor = self.scale_factor();

        self.layout_engine.as_mut().unwrap().request_layout(
            style,
            rem_size,
            scale_factor,
            &cx.layout_id_buffer,
        )
    }

    /// Add a node to the layout tree for the current frame. Instead of taking a `Style` and children,
    /// this variant takes a function that is invoked during layout so you can use arbitrary logic to
    /// determine the element's size. One place this is used internally is when measuring text.
    ///
    /// The given closure is invoked at layout time with the known dimensions and available space and
    /// returns a `Size`.
    ///
    /// This method should only be called as part of the request_layout or prepaint phase of element drawing.
    pub fn request_measured_layout<F>(&mut self, style: Style, measure: F) -> LayoutId
    where
        F: Fn(Size<Option<Pixels>>, Size<AvailableSpace>, &mut Window, &mut App) -> Size<Pixels>
            + 'static,
    {
        self.invalidator.debug_assert_prepaint();

        let rem_size = self.rem_size();
        let scale_factor = self.scale_factor();
        self.layout_engine
            .as_mut()
            .unwrap()
            .request_measured_layout(style, rem_size, scale_factor, measure)
    }

    /// Compute the layout for the given id within the given available space.
    /// This method is called for its side effect, typically by the framework prior to painting.
    /// After calling it, you can request the bounds of the given layout node id or any descendant.
    ///
    /// This method should only be called as part of the prepaint phase of element drawing.
    pub fn compute_layout(
        &mut self,
        layout_id: LayoutId,
        available_space: Size<AvailableSpace>,
        cx: &mut App,
    ) {
        self.invalidator.debug_assert_prepaint();

        let mut layout_engine = self.layout_engine.take().unwrap();
        layout_engine.compute_layout(layout_id, available_space, self, cx);
        self.layout_engine = Some(layout_engine);
    }

    /// Applies a hard border-box maximum and recomputes the same layout subtree.
    /// Existing tighter maximums are retained. Relative limits resolve against
    /// `maximum`; conflicting minimums are capped. Sizes are logical pixels and
    /// ancestor element transforms are not applied to this layout operation.
    /// Call during prepaint, before prepainting any element in the subtree.
    pub fn constrain_layout(&mut self, layout_id: LayoutId, maximum: Size<Pixels>, cx: &mut App) {
        self.invalidator.debug_assert_prepaint();
        let scale_factor = self.scale_factor();
        self.layout_engine
            .as_mut()
            .unwrap()
            .constrain_layout(layout_id, maximum, scale_factor);
        self.compute_layout(layout_id, maximum.map(AvailableSpace::Definite), cx);
    }

    /// Replaces a dynamic border-box maximum for this frame's layout node.
    /// The first call retains the node's user style; later calls can grow the
    /// dynamic cap while keeping original max/min/percentage constraints.
    /// Percentage limits resolve against the explicit containing block, not
    /// against a cap that may shrink during the same frame.
    /// Any dynamic minimum and additional `constrain_layout` limits remain effective. The baseline is
    /// discarded with the current frame. Call before prepainting the subtree.
    pub fn set_layout_maximum(
        &mut self,
        layout_id: LayoutId,
        maximum: Size<Pixels>,
        containing_block: Size<Pixels>,
        cx: &mut App,
    ) {
        self.invalidator.debug_assert_prepaint();
        let scale_factor = self.scale_factor();
        self.layout_engine.as_mut().unwrap().set_layout_maximum(
            layout_id,
            maximum,
            containing_block,
            scale_factor,
        );
        self.compute_layout(
            layout_id,
            containing_block.map(AvailableSpace::Definite),
            cx,
        );
    }

    /// Replaces both dynamic bounds atomically and recomputes the same subtree.
    /// Unlike `set_layout_maximum`, `minimum: None` explicitly removes a dynamic
    /// minimum. Original user limits and `constrain_layout` caps remain effective.
    /// Values must be finite and nonnegative. Call during prepaint before children.
    pub fn set_layout_constraints(
        &mut self,
        layout_id: LayoutId,
        constraints: LayoutConstraints,
        cx: &mut App,
    ) {
        self.invalidator.debug_assert_prepaint();
        let scale_factor = self.scale_factor();
        self.layout_engine.as_mut().unwrap().set_layout_constraints(
            layout_id,
            constraints,
            scale_factor,
        );
        self.compute_layout(
            layout_id,
            constraints.containing_block.map(AvailableSpace::Definite),
            cx,
        );
    }

    /// Replaces dynamic preferred border-box dimensions for user-auto axes.
    /// Explicit user sizes, including percentages, take priority. Original and
    /// dynamic minimum/maximum bounds and independent hard caps remain effective.
    /// An absent axis removes its hint. Call during prepaint before children.
    pub fn set_layout_preferred_size(
        &mut self,
        layout_id: LayoutId,
        preferred: Size<Option<Pixels>>,
        containing_block: Size<Pixels>,
        cx: &mut App,
    ) {
        self.invalidator.debug_assert_prepaint();
        let scale_factor = self.scale_factor();
        self.layout_engine
            .as_mut()
            .unwrap()
            .set_layout_preferred_size(layout_id, preferred, containing_block, scale_factor);
        self.compute_layout(
            layout_id,
            containing_block.map(AvailableSpace::Definite),
            cx,
        );
    }

    /// Reads an ordinary scroll container's bounded range from current layout.
    /// This uses immediate child border boxes plus padding, matching Div's
    /// prepaint scroll measurement. It does not apply visual element transforms.
    pub fn layout_scroll_max_offset(&mut self, layout_id: LayoutId) -> Point<Pixels> {
        self.invalidator.debug_assert_prepaint();
        let scale_factor = self.scale_factor();
        self.layout_engine
            .as_mut()
            .unwrap()
            .layout_scroll_max_offset(layout_id, scale_factor)
    }

    /// Prepares an ordinary scroll viewport from current-frame layout and
    /// consumes queued descendant reveal before child prepaint. Repeating this
    /// measurement does not repeat an already consumed reveal request.
    pub fn prepare_scroll(
        &mut self,
        layout_id: LayoutId,
        handle: &crate::ScrollHandle,
        padding: Edges<Pixels>,
    ) {
        self.invalidator.debug_assert_prepaint();
        let scale = self.scale_factor();
        let mut geometry = self
            .layout_engine
            .as_mut()
            .unwrap()
            .scroll_layout_geometry(layout_id, scale);
        let offset = self.pixel_snap_point(self.element_offset());
        geometry.bounds.origin += offset;
        for child in &mut geometry.children {
            child.origin += offset;
        }
        handle.prepare_layout_geometry(geometry, padding, self);
    }

    /// Obtain the bounds computed for the given LayoutId relative to the window. This method will usually be invoked by
    /// GPUI itself automatically in order to pass your element its `Bounds` automatically.
    ///
    /// This method should only be called as part of element drawing.
    pub fn layout_bounds(&mut self, layout_id: LayoutId) -> Bounds<Pixels> {
        self.invalidator.debug_assert_prepaint();

        let scale_factor = self.scale_factor();
        let mut bounds = self
            .layout_engine
            .as_mut()
            .unwrap()
            .layout_bounds(layout_id, scale_factor)
            .map(Into::into);
        let snapped_offset = self.pixel_snap_point(self.element_offset());
        bounds.origin += snapped_offset;
        bounds
    }

    /// Draws a subtree without pointer targeting or pointer event registration.
    /// Keyboard actions, focus stops, accessibility and drawing remain enabled.
    /// Nested scopes cannot re-enable pointer events suppressed by an ancestor.
    pub fn with_pointer_events_disabled<R>(&mut self, draw: impl FnOnce(&mut Self) -> R) -> R {
        self.pointer_events_disabled_depth += 1;
        let result = draw(self);
        self.pointer_events_disabled_depth -= 1;
        result
    }

    /// Whether the currently drawn subtree excludes pointer input only.
    pub fn are_pointer_events_disabled(&self) -> bool {
        self.pointer_events_disabled_depth > 0
    }

    /// Paints content while excluding its input, focus stops and accessibility nodes.
    pub fn with_inert_content<R>(&mut self, draw: impl FnOnce(&mut Self) -> R) -> R {
        self.inert_content_depth += 1;
        let result = draw(self);
        self.inert_content_depth -= 1;
        result
    }

    /// Whether the currently drawn subtree excludes user interaction.
    pub fn is_content_inert(&self) -> bool {
        self.inert_content_depth > 0
    }

    /// This method should be called during `prepaint`. You can use
    /// the returned [Hitbox] during `paint` or in an event handler
    /// to determine whether the inserted hitbox was the topmost.
    ///
    /// This method should only be called as part of the prepaint phase of element drawing.
    /// Inserts a hitbox, excluding inert content from pointer hit testing.
    pub fn insert_hitbox(&mut self, bounds: Bounds<Pixels>, behavior: HitboxBehavior) -> Hitbox {
        self.invalidator.debug_assert_prepaint();

        let content_mask = self.content_mask();
        let mut id = self.next_hitbox_id;
        self.next_hitbox_id = self.next_hitbox_id.next();
        let hitbox = Hitbox {
            id,
            bounds: if self.is_content_inert() {
                Bounds::default()
            } else {
                self.element_scale.bounds(bounds)
            },
            content_mask,
            rounded_masks: self.rounded_content_masks.clone(),
            behavior: if self.are_pointer_events_disabled() {
                HitboxBehavior::IgnorePointer
            } else {
                behavior
            },
        };
        self.next_frame.hitboxes.push(hitbox.clone());
        hitbox
    }

    /// Set a hitbox which will act as a control area of the platform window.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn insert_window_control_hitbox(&mut self, area: WindowControlArea, hitbox: Hitbox) {
        self.invalidator.debug_assert_paint();
        if !self.are_pointer_events_disabled() {
            self.next_frame.window_control_hitboxes.push((area, hitbox));
        }
    }

    /// Sets the key context for the current element. This context will be used to translate
    /// keybindings into actions.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn set_key_context(&mut self, context: KeyContext) {
        self.invalidator.debug_assert_paint();
        self.next_frame.dispatch_tree.set_key_context(context);
    }

    /// Sets the focus handle for the current element. This handle will be used to manage focus state
    /// and keyboard event dispatch for the element.
    ///
    /// This method should only be called as part of the prepaint phase of element drawing.
    pub fn set_focus_handle(&mut self, focus_handle: &FocusHandle, _: &App) {
        if self.is_content_inert() {
            return;
        }
        self.invalidator.debug_assert_prepaint();
        if focus_handle.is_focused(self) {
            self.next_frame.focus = Some(focus_handle.id);
        }
        self.next_frame.dispatch_tree.set_focus_id(focus_handle.id);
    }

    /// Sets the view id for the current element, which will be used to manage view caching.
    ///
    /// This method should only be called as part of element prepaint. We plan on removing this
    /// method eventually when we solve some issues that require us to construct editor elements
    /// directly instead of always using editors via views.
    pub fn set_view_id(&mut self, view_id: EntityId) {
        self.invalidator.debug_assert_prepaint();
        self.next_frame.dispatch_tree.set_view_id(view_id);
    }

    /// Get the entity ID for the currently rendering view
    pub fn current_view(&self) -> EntityId {
        self.invalidator.debug_assert_paint_or_prepaint();
        self.rendered_entity_stack.last().copied().unwrap()
    }

    #[inline]
    pub(crate) fn with_rendered_view<R>(
        &mut self,
        id: EntityId,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.rendered_entity_stack.push(id);
        let result = f(self);
        self.rendered_entity_stack.pop();
        result
    }

    /// Executes the provided function with the specified image cache.
    pub fn with_image_cache<F, R>(&mut self, image_cache: Option<AnyImageCache>, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        if let Some(image_cache) = image_cache {
            self.image_cache_stack.push(image_cache);
            let result = f(self);
            self.image_cache_stack.pop();
            result
        } else {
            f(self)
        }
    }

    /// Sets an input handler, such as [`ElementInputHandler`][element_input_handler], which interfaces with the
    /// platform to receive textual input with proper integration with concerns such
    /// as IME interactions. This handler will be active for the upcoming frame until the following frame is
    /// rendered.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    ///
    /// [element_input_handler]: crate::ElementInputHandler
    pub fn handle_input(
        &mut self,
        focus_handle: &FocusHandle,
        input_handler: impl InputHandler,
        cx: &App,
    ) {
        self.invalidator.debug_assert_paint();

        if focus_handle.is_focused(self) {
            let cx = self.to_async(cx);
            self.next_frame.input_handlers.push(Some(
                PlatformInputHandler::new(cx, Box::new(input_handler)).with_focus(focus_handle.id),
            ));
        }
    }

    /// Notifies native text services that the focused component's text changed.
    ///
    /// Text components should call this after application-driven edits, in addition
    /// to notifying GPUI to redraw. Unfocused or unregistered components are ignored.
    pub fn notify_text_input_changed(&self, focus_handle: &FocusHandle) {
        if self.focused_text_input == Some(focus_handle.id) && focus_handle.is_focused(self) {
            self.platform_window
                .text_input_state_changed(TextInputStateChange::ContentChanged);
        }
    }

    /// Notifies native text services that the focused component's selection changed.
    ///
    /// Text components should call this after application-driven selection changes,
    /// in addition to notifying GPUI to redraw.
    pub fn notify_text_selection_changed(&self, focus_handle: &FocusHandle) {
        if self.focused_text_input == Some(focus_handle.id) && focus_handle.is_focused(self) {
            self.platform_window
                .text_input_state_changed(TextInputStateChange::SelectionChanged);
        }
    }

    /// Forwards the focused input handler's [`TextInputConfiguration`] to the
    /// platform window when it differs from the last forwarded value. With no
    /// input handler the default configuration applies, so a field's
    /// preferences don't outlive its focus.
    fn apply_text_input_configuration(&mut self, cx: &mut App) {
        let configuration = match self.platform_window.take_input_handler() {
            Some(mut input_handler) => {
                let configuration = input_handler.text_input_configuration(self, cx);
                self.platform_window.set_input_handler(input_handler);
                configuration
            }
            None => TextInputConfiguration::default(),
        };
        if self.last_text_input_configuration.as_ref() != Some(&configuration) {
            self.platform_window
                .set_text_input_configuration(configuration.clone());
            self.last_text_input_configuration = Some(configuration);
        }
    }

    /// Register a mouse event listener on the window for the next frame. The type of event
    /// is determined by the first parameter of the given listener. When the next frame is rendered
    /// the listener will be cleared.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn on_mouse_event<Event: MouseEvent>(
        &mut self,
        mut listener: impl FnMut(&Event, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        if self.is_content_inert() || self.are_pointer_events_disabled() {
            return;
        }
        self.invalidator.debug_assert_paint();

        self.next_frame.mouse_listeners.push(Some(Box::new(
            move |event: &dyn Any, phase: DispatchPhase, window: &mut Window, cx: &mut App| {
                if let Some(event) = event.downcast_ref() {
                    listener(event, phase, window, cx)
                }
            },
        )));
    }

    /// Register a key event listener on this node for the next frame. The type of event
    /// is determined by the first parameter of the given listener. When the next frame is rendered
    /// the listener will be cleared.
    ///
    /// This is a fairly low-level method, so prefer using event handlers on elements unless you have
    /// a specific need to register a listener yourself.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn on_key_event<Event: KeyEvent>(
        &mut self,
        listener: impl Fn(&Event, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        if self.is_content_inert() {
            return;
        }
        self.invalidator.debug_assert_paint();

        self.next_frame.dispatch_tree.on_key_event(Rc::new(
            move |event: &dyn Any, phase, window: &mut Window, cx: &mut App| {
                if let Some(event) = event.downcast_ref::<Event>() {
                    listener(event, phase, window, cx)
                }
            },
        ));
    }

    /// Register a modifiers changed event listener on the window for the next frame.
    ///
    /// This is a fairly low-level method, so prefer using event handlers on elements unless you have
    /// a specific need to register a global listener.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn on_modifiers_changed(
        &mut self,
        listener: impl Fn(&ModifiersChangedEvent, &mut Window, &mut App) + 'static,
    ) {
        self.invalidator.debug_assert_paint();

        self.next_frame.dispatch_tree.on_modifiers_changed(Rc::new(
            move |event: &ModifiersChangedEvent, window: &mut Window, cx: &mut App| {
                listener(event, window, cx)
            },
        ));
    }

    /// Register a listener to be called when the given focus handle or one of its descendants receives focus.
    /// This does not fire if the given focus handle - or one of its descendants - was previously focused.
    /// Returns a subscription and persists until the subscription is dropped.
    pub fn on_focus_in(
        &mut self,
        handle: &FocusHandle,
        cx: &mut App,
        mut listener: impl FnMut(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let focus_id = handle.id;
        let (subscription, activate) =
            self.new_focus_listener(Box::new(move |event, window, cx| {
                if event.is_focus_in(focus_id) {
                    listener(window, cx);
                }
                true
            }));
        cx.defer(move |_| activate());
        subscription
    }

    /// Register a listener to be called when the given focus handle or one of its descendants loses focus.
    /// Returns a subscription and persists until the subscription is dropped.
    pub fn on_focus_out(
        &mut self,
        handle: &FocusHandle,
        cx: &mut App,
        mut listener: impl FnMut(FocusOutEvent, &mut Window, &mut App) + 'static,
    ) -> Subscription {
        let focus_id = handle.id;
        let (subscription, activate) =
            self.new_focus_listener(Box::new(move |event, window, cx| {
                if let Some(blurred_id) = event.previous_focus_path.last().copied()
                    && event.is_focus_out(focus_id)
                {
                    let event = FocusOutEvent {
                        blurred: WeakFocusHandle {
                            id: blurred_id,
                            handles: Arc::downgrade(&cx.focus_handles),
                        },
                    };
                    listener(event, window, cx)
                }
                true
            }));
        cx.defer(move |_| activate());
        subscription
    }

    fn reset_cursor_style(&self, cx: &mut App) {
        // Set the cursor only if we're the active window.
        if self.is_window_hovered() {
            let style = self
                .rendered_frame
                .cursor_style(self)
                .unwrap_or(CursorStyle::Arrow);
            cx.platform.set_cursor_style(style);
        }
    }

    /// Dispatch a given keystroke as though the user had typed it.
    /// You can create a keystroke with Keystroke::parse("").
    pub fn dispatch_keystroke(&mut self, keystroke: Keystroke, cx: &mut App) -> bool {
        let keystroke = keystroke.with_simulated_ime();
        let result = self.dispatch_event(
            PlatformInput::KeyDown(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
        if !result.propagate {
            return true;
        }

        if let Some(input) = keystroke.key_char
            && let Some(mut input_handler) = self.platform_window.take_input_handler()
        {
            input_handler.dispatch_input(&input, self, cx);
            self.platform_window.set_input_handler(input_handler);
            return true;
        }

        false
    }

    /// Return a key binding string for an action, to display in the UI. Uses the highest precedence
    /// binding for the action (last binding added to the keymap).
    pub fn keystroke_text_for(&self, action: &dyn Action) -> String {
        self.highest_precedence_binding_for_action(action)
            .map(|binding| {
                binding
                    .keystrokes()
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_else(|| action.name().to_string())
    }

    /// Dispatch a mouse, keyboard, or touch event on the window.
    #[profiling::function]
    pub fn dispatch_event(&mut self, event: PlatformInput, cx: &mut App) -> DispatchEventResult {
        #[cfg(feature = "profiler")]
        self.window_profiler.begin_input(event.kind_name());
        let update_count_before = self.invalidator.update_count();
        // Track input modality for focus-visible styling and hover suppression.
        // Hover is suppressed during keyboard modality so that keyboard navigation
        // doesn't show hover highlights on the item under the mouse cursor.
        let old_modality = self.last_input_modality;
        self.last_input_modality = match &event {
            PlatformInput::KeyDown(_) => InputModality::Keyboard,
            PlatformInput::MouseMove(_) | PlatformInput::RelativeMouseMove(_) | PlatformInput::MouseDown(_) => InputModality::Mouse,
            PlatformInput::Touch(_) => InputModality::Touch,
            _ => self.last_input_modality,
        };
        if self.last_input_modality != old_modality {
            self.refresh();
        }

        // Handlers may set this to false by calling `stop_propagation`.
        cx.propagate_event = true;
        // Handlers may set this to true by calling `prevent_default`.
        self.default_prevented = false;

        let event = match event {
            // Track the mouse position with our own state, since accessing the platform
            // API for the mouse position can only occur on the main thread.
            PlatformInput::MouseMove(mouse_move) => {
                self.mouse_position = mouse_move.position;
                self.modifiers = mouse_move.modifiers;
                PlatformInput::MouseMove(mouse_move)
            }
            PlatformInput::RelativeMouseMove(relative) => {
                self.modifiers = relative.modifiers;
                PlatformInput::RelativeMouseMove(relative)
            }
            PlatformInput::MouseDown(mouse_down) => {
                self.mouse_position = mouse_down.position;
                self.modifiers = mouse_down.modifiers;
                PlatformInput::MouseDown(mouse_down)
            }
            PlatformInput::MouseUp(mouse_up) => {
                self.mouse_position = mouse_up.position;
                self.modifiers = mouse_up.modifiers;
                PlatformInput::MouseUp(mouse_up)
            }
            PlatformInput::MousePressure(mouse_pressure) => {
                PlatformInput::MousePressure(mouse_pressure)
            }
            PlatformInput::MouseExited(mouse_exited) => {
                self.modifiers = mouse_exited.modifiers;
                PlatformInput::MouseExited(mouse_exited)
            }
            PlatformInput::ModifiersChanged(modifiers_changed) => {
                self.modifiers = modifiers_changed.modifiers;
                self.capslock = modifiers_changed.capslock;
                PlatformInput::ModifiersChanged(modifiers_changed)
            }
            PlatformInput::Scroll(scroll_wheel) => {
                self.mouse_position = scroll_wheel.position;
                self.modifiers = scroll_wheel.modifiers;
                PlatformInput::Scroll(scroll_wheel)
            }
            PlatformInput::Pinch(pinch) => {
                self.mouse_position = pinch.position;
                self.modifiers = pinch.modifiers;
                PlatformInput::Pinch(pinch)
            }
            // Translate dragging and dropping of external files from the operating system
            // to internal drag and drop events.
            PlatformInput::FileDrop(file_drop) => match file_drop {
                FileDropEvent::Entered { position, paths } => {
                    self.mouse_position = position;
                    let source_window = self.handle.window_id();
                    if !cx.restore_platform_drag(source_window) && cx.active_drag.is_none() {
                        cx.active_drag = Some(AnyDrag {
                            value: Arc::new(paths.clone()),
                            view: cx.new(|_| paths).into(),
                            cursor_offset: position,
                            cursor_style: None,
                            external_payload_source: None,
                        });
                    }
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        pressed_button: Some(MouseButton::Left),
                        modifiers: Modifiers::default(),
                    })
                }
                FileDropEvent::Pending { position } => {
                    self.mouse_position = position;
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        pressed_button: Some(MouseButton::Left),
                        modifiers: Modifiers::default(),
                    })
                }
                FileDropEvent::Submit { position } => {
                    cx.activate(true);
                    self.mouse_position = position;
                    PlatformInput::MouseUp(MouseUpEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    })
                }
                FileDropEvent::Exited => {
                    if !cx.hand_restored_drag_to_platform(self.handle.window_id()) {
                        cx.active_drag.take();
                    }
                    self.refresh();
                    PlatformInput::FileDrop(FileDropEvent::Exited)
                }
                FileDropEvent::Ended => {
                    cx.end_platform_drag(self.handle.window_id());
                    self.refresh();
                    PlatformInput::FileDrop(FileDropEvent::Ended)
                }
            },
            PlatformInput::Touch(touch) => PlatformInput::Touch(touch),
            PlatformInput::LongPress(long_press) => {
                self.mouse_position = if long_press.phase == crate::TouchPhase::Started {
                    long_press.start_position
                } else {
                    long_press.position
                };
                if long_press.phase == crate::TouchPhase::Started {
                    self.long_press_capture = None;
                }
                PlatformInput::LongPress(long_press)
            }
            PlatformInput::TouchDrag(touch_drag) => {
                self.mouse_position = touch_drag.start_position;
                PlatformInput::TouchDrag(touch_drag)
            }
            PlatformInput::BackGesture(back) => {
                self.mouse_position = back.start_position;
                PlatformInput::BackGesture(back)
            }
            PlatformInput::KeyDown(_) | PlatformInput::KeyUp(_) => event,
        };

        let relative_valid = !matches!(&event, PlatformInput::RelativeMouseMove(_)) || self.pointer_lock().is_some();
        if !relative_valid {
            self.cancel_pointer_lock();
        } else if let Some(any_mouse_event) = event.mouse_event() {
            self.dispatch_mouse_event(any_mouse_event, cx);
        } else if let Some(any_key_event) = event.keyboard_event() {
            self.dispatch_key_event(any_key_event, cx);
        } else if let Some(touch_event) = event.touch_event() {
            self.dispatch_touch_event(touch_event, cx);
        }
        if let PlatformInput::LongPress(long_press) = &event {
            match long_press.phase {
                crate::TouchPhase::Started if !self.default_prevented => {
                    self.long_press_capture = None;
                }
                crate::TouchPhase::Ended | crate::TouchPhase::Cancelled => {
                    self.long_press_capture = None;
                }
                crate::TouchPhase::Started | crate::TouchPhase::Moved => {}
            }
        }

        // Must run after the move is dispatched: the platform owns the gesture afterwards, so this
        // is the last chance for drag listeners to see the pointer leave and reset their state.
        self.promote_external_drag_to_platform(&event, cx);

        let caused_invalidation = self.invalidator.update_count() > update_count_before;
        if caused_invalidation {
            self.input_rate_tracker.borrow_mut().record_input();
        }
        #[cfg(feature = "profiler")]
        self.window_profiler.end_input(caused_invalidation);

        DispatchEventResult {
            propagate: cx.propagate_event,
            default_prevented: self.default_prevented,
        }
    }

    fn promote_external_drag_to_platform(&mut self, event: &PlatformInput, cx: &mut App) {
        let PlatformInput::MouseMove(mouse_move) = event else {
            return;
        };
        if mouse_move.pressed_button != Some(MouseButton::Left) {
            return;
        }
        if Bounds::new(Point::default(), self.viewport_size).contains(&mouse_move.position) {
            return;
        }
        if !self.platform_window.can_start_external_drag() {
            return;
        }
        let Some(payload_source) = cx
            .active_drag
            .as_mut()
            .and_then(|drag| drag.external_payload_source.take())
        else {
            return;
        };
        let Some(payload) = payload_source(self, cx) else {
            return;
        };
        if self.platform_window.start_external_drag(&payload)
            && cx.hand_active_drag_to_platform(self.handle.window_id())
        {
            self.refresh();
        }
    }

    /// Whether recognized touch pans may use the platform's predicted touch
    /// positions ([`TouchEvent::predicted_position`]) to compensate for input
    /// latency. Defaults to true.
    pub fn touch_prediction_enabled(&self) -> bool {
        self.touch_prediction_enabled
    }

    /// Sets whether recognized touch pans may use the platform's predicted
    /// touch positions. Disabling drops [`TouchEvent::predicted_position`]
    /// before gesture recognition, so pans track only raw touch positions.
    pub fn set_touch_prediction_enabled(&mut self, enabled: bool) {
        self.touch_prediction_enabled = enabled;
    }

    /// Runs the portable gesture recognizer over a raw touch event and
    /// dispatches whatever it resolves (scroll steps, synthesized taps)
    /// through the ordinary mouse-event path.
    fn dispatch_touch_event(&mut self, event: &TouchEvent, cx: &mut App) {
        let mut event = event.clone();
        if !self.touch_prediction_enabled {
            event.predicted_position = None;
        }
        let recognized_gestures = self.touch_gestures.handle_event(&event);
        if event.phase == crate::TouchPhase::Started
            && let Some(touch_drag) = self.touch_gestures.offer_touch_drag(event.id)
        {
            self.dispatch_recognized_touch_gesture(touch_drag, cx);
        }
        if event.phase == crate::TouchPhase::Started
            && self.touch_gestures.pending_long_press().is_some()
        {
            self.long_press_capture = None;
        }
        let mut tapped = false;
        for gesture in recognized_gestures {
            tapped |= matches!(gesture, RecognizedTouchGesture::Tap { .. });
            self.dispatch_recognized_touch_gesture(gesture, cx);
        }
        if event.phase == crate::TouchPhase::Started {
            self.schedule_long_press_timer(cx);
        } else if self.touch_gestures.pending_long_press().is_none() {
            self.long_press_timer.take();
        }
        // The platform's touch-release handler may inspect the input handler
        // as soon as this dispatch returns (the web platform decides virtual
        // keyboard visibility there, inside the user gesture). Input handlers
        // are registered during draw, so draw now to make them reflect any
        // focus change the tap just caused.
        if tapped && self.invalidator.is_dirty() {
            self.draw(cx).clear(cx);
        }
        if self.touch_gestures.has_momentum() {
            self.schedule_touch_momentum_tick();
        }
    }

    fn dispatch_recognized_touch_gesture(&mut self, gesture: RecognizedTouchGesture, cx: &mut App) {
        match gesture {
            RecognizedTouchGesture::Scroll(scroll_wheel) => {
                self.mouse_position = scroll_wheel.position;
                cx.propagate_event = true;
                self.dispatch_mouse_event(&scroll_wheel, cx);
            }
            RecognizedTouchGesture::Tap { down, up } => {
                self.mouse_position = up.position;
                cx.propagate_event = true;
                self.dispatch_mouse_event(&down, cx);
                cx.propagate_event = true;
                self.dispatch_mouse_event(&up, cx);
            }
            RecognizedTouchGesture::TouchDrag(touch_drag) => {
                self.mouse_position = touch_drag.start_position;
                cx.propagate_event = true;
                self.default_prevented = false;
                let started = touch_drag.phase == crate::TouchPhase::Started;
                self.dispatch_mouse_event(&touch_drag, cx);
                if started {
                    self.touch_gestures
                        .resolve_touch_drag(self.default_prevented);
                }
            }
            RecognizedTouchGesture::LongPress(long_press) => {
                self.mouse_position = if long_press.phase == crate::TouchPhase::Started {
                    long_press.start_position
                } else {
                    long_press.position
                };
                cx.propagate_event = true;
                self.default_prevented = false;
                let started = long_press.phase == crate::TouchPhase::Started;
                let ended = matches!(
                    long_press.phase,
                    crate::TouchPhase::Ended | crate::TouchPhase::Cancelled
                );
                self.dispatch_mouse_event(&long_press, cx);
                if started {
                    let claimed = self.default_prevented;
                    self.touch_gestures.resolve_long_press(claimed);
                    if !claimed {
                        self.long_press_capture = None;
                    }
                }
                if ended {
                    self.long_press_capture = None;
                }
            }
        }
    }

    fn schedule_long_press_timer(&mut self, cx: &mut App) {
        self.long_press_timer.take();
        let Some((touch_id, duration)) = self.touch_gestures.pending_long_press() else {
            return;
        };
        self.long_press_timer = Some(self.spawn(cx, async move |cx| {
            cx.background_executor.timer(duration).await;
            cx.update(move |window, cx| {
                window.long_press_timer.take();
                if let Some(gesture) = window.touch_gestures.offer_long_press(touch_id) {
                    window.dispatch_recognized_touch_gesture(gesture, cx);
                }
            })
            .log_err();
        }));
    }

    fn schedule_touch_momentum_tick(&mut self) {
        self.on_next_frame(|window, cx| {
            if let Some(gesture) = window.touch_gestures.tick_momentum() {
                window.dispatch_recognized_touch_gesture(gesture, cx);
            }
            if window.touch_gestures.has_momentum() {
                window.schedule_touch_momentum_tick();
            }
        });
    }

    fn dispatch_mouse_event(&mut self, event: &dyn Any, cx: &mut App) {
        if let Some(scroll) = event.downcast_ref::<crate::ScrollEvent>() {
            if !scroll.is_continuous()
                || matches!(
                    scroll.touch_phase,
                    crate::TouchPhase::Started | crate::TouchPhase::Cancelled
                )
            {
                self.scroll_gesture_owner = None;
            }
        }
        if !event.is::<crate::RelativeMouseMoveEvent>() {
            let hit_test = self.rendered_frame.hit_test(self.mouse_position());
            if hit_test != self.mouse_hit_test {
                self.mouse_hit_test = hit_test;
                self.reset_cursor_style(cx);
            }
        }

        #[cfg(any(feature = "inspector", debug_assertions))]
        if self.is_inspector_picking(cx) {
            self.handle_inspector_mouse_event(event, cx);
            // When inspector is picking, all other mouse handling is skipped.
            return;
        }

        let mut mouse_listeners = mem::take(&mut self.rendered_frame.mouse_listeners);

        // Capture phase, events bubble from back to front. Handlers for this phase are used for
        // special purposes, such as detecting events outside of a given Bounds.
        for listener in &mut mouse_listeners {
            let listener = listener.as_mut().unwrap();
            listener(event, DispatchPhase::Capture, self, cx);
            if !cx.propagate_event {
                break;
            }
        }

        // Bubble phase, where most normal handlers do their work.
        if cx.propagate_event {
            for listener in mouse_listeners.iter_mut().rev() {
                let listener = listener.as_mut().unwrap();
                listener(event, DispatchPhase::Bubble, self, cx);
                if !cx.propagate_event {
                    break;
                }
            }
        }

        self.rendered_frame.mouse_listeners = mouse_listeners;

        if cx.has_active_drag() {
            if event.is::<MouseMoveEvent>() {
                // If this was a mouse move event, redraw the window so that the
                // active drag can follow the mouse cursor.
                self.refresh();
            } else if event.is::<MouseUpEvent>() {
                // If this was a mouse up event, cancel the active drag and redraw
                // the window.
                cx.active_drag = None;
                self.refresh();
            }
        }

        // Physical release commits in listeners first; cleanup never manufactures a release.
        if event.downcast_ref::<MouseUpEvent>().is_some_and(|event|
            self.pointer_lock.is_none() || event.button == MouseButton::Left) {
            self.release_pointer();
        } else if event.downcast_ref::<crate::RelativeMouseMoveEvent>()
            .is_some_and(|event| event.pressed_button != Some(MouseButton::Left)) {
            self.release_pointer();
        }
    }

    // If modifiers are not excessive (e.g. AltGr), and the input handler is accepting text input,
    // we prefer the text input over bindings.
    fn input_preference(&mut self, event: &dyn Any, cx: &mut App) -> InputPreference {
        let prefer_character_input = event
            .downcast_ref::<KeyDownEvent>()
            .is_some_and(|key_down_event| key_down_event.prefer_character_input);
        if !prefer_character_input {
            return InputPreference::KeyBindings;
        }
        let Some(mut input_handler) = self.platform_window.take_input_handler() else {
            return InputPreference::KeyBindings;
        };
        let accepts_text_input = input_handler.accepts_text_input(self, cx);
        self.platform_window.set_input_handler(input_handler);
        if accepts_text_input {
            InputPreference::CharacterInput
        } else {
            InputPreference::KeyBindings
        }
    }

    fn dispatch_key_event(&mut self, event: &dyn Any, cx: &mut App) {
        if self.invalidator.is_dirty() {
            self.draw(cx).clear(cx);
        }

        let mut node_id = self.focus_node_id_in_rendered_frame(self.focus);
        let mut dispatch_path = self.rendered_frame.dispatch_tree.dispatch_path(node_id);

        let mut keystroke: Option<Keystroke> = None;

        if let Some(event) = event.downcast_ref::<ModifiersChangedEvent>() {
            if event.modifiers.number_of_modifiers() == 0
                && self.pending_modifier.modifiers.number_of_modifiers() == 1
                && !self.pending_modifier.saw_other_input
            {
                let key = match self.pending_modifier.modifiers {
                    modifiers if modifiers.shift => Some("shift"),
                    modifiers if modifiers.control => Some("control"),
                    modifiers if modifiers.alt => Some("alt"),
                    modifiers if modifiers.platform => Some("platform"),
                    modifiers if modifiers.function => Some("function"),
                    _ => None,
                };
                if let Some(key) = key {
                    keystroke = Some(Keystroke {
                        key: key.to_string(),
                        key_char: None,
                        modifiers: Modifiers::default(),
                    });
                }
            }

            if self.pending_modifier.modifiers.number_of_modifiers() == 0
                && event.modifiers.number_of_modifiers() == 1
            {
                self.pending_modifier.saw_other_input = false
            } else if event.modifiers.number_of_modifiers() > 1 {
                self.pending_modifier.saw_other_input = true
            }
            self.pending_modifier.modifiers = event.modifiers
        } else if let Some(key_down_event) = event.downcast_ref::<KeyDownEvent>() {
            self.pending_modifier.saw_other_input = true;
            keystroke = Some(key_down_event.keystroke.clone());
            if key_down_event.keystroke.key_char.is_some()
                && matches!(
                    cx.cursor_hide_mode,
                    CursorHideMode::OnTyping | CursorHideMode::OnTypingAndAction
                )
            {
                cx.platform.hide_cursor_until_mouse_moves();
            }
        }

        let Some(keystroke) = keystroke else {
            self.finish_dispatch_key_event(
                event,
                None,
                InputPreference::KeyBindings,
                dispatch_path,
                self.context_stack(),
                cx,
            );
            return;
        };

        let input_preference = self.input_preference(event, cx);

        cx.propagate_event = true;
        self.dispatch_keystroke_interceptors(
            &keystroke,
            input_preference,
            self.context_stack(),
            cx,
        );
        if !cx.propagate_event {
            self.finish_dispatch_key_event(
                event,
                Some(&keystroke),
                input_preference,
                dispatch_path,
                self.context_stack(),
                cx,
            );
            return;
        }

        let mut currently_pending = self.pending_input.take().unwrap_or_default();
        if currently_pending.focus.is_some() && currently_pending.focus != self.focus {
            currently_pending = PendingInput::default();
        }

        let mut held = mem::take(&mut currently_pending.held);
        held.push(
            event
                .downcast_ref::<KeyDownEvent>()
                .is_some_and(|event| event.is_held),
        );
        let had_pending = !currently_pending.keystrokes.is_empty();
        let prepared = if !had_pending
            && event.is::<KeyDownEvent>()
            && self.input_preference(event, cx) == InputPreference::KeyBindings
        {
            self.prepare_key_text(&keystroke, cx)
        } else {
            None
        };
        let mapped = if let Some((current, path, resolved)) = prepared {
            node_id = current;
            dispatch_path = path;
            resolved
        } else {
            None
        };
        let mut match_result = mapped.unwrap_or_else(|| {
            self.rendered_frame.dispatch_tree.dispatch_key(
                currently_pending.keystrokes,
                keystroke.clone(),
                &dispatch_path,
            )
        });
        if !match_result.to_replay.is_empty() {
            let text_replayed =
                self.replay_pending_input(mem::take(&mut match_result.to_replay), &held, cx);
            cx.propagate_event = true;
            if had_pending && match_result.sequence_len == 1 {
                if text_replayed {
                    // A typed prefix may legally move focus before its suffix.
                    if self.invalidator.is_dirty() {
                        self.draw(cx).clear(cx);
                    }
                    node_id = self.focus_node_id_in_rendered_frame(self.focus);
                    dispatch_path = self.rendered_frame.dispatch_tree.dispatch_path(node_id);
                }
                let prepared = if event.is::<KeyDownEvent>()
                    && self.input_preference(event, cx) == InputPreference::KeyBindings
                {
                    self.prepare_key_text(&keystroke, cx)
                } else {
                    None
                };
                if let Some((current, path, resolved)) = prepared {
                    node_id = current;
                    dispatch_path = path;
                    match_result = resolved.unwrap_or_else(|| {
                        self.rendered_frame.dispatch_tree.dispatch_key(
                            SmallVec::new(),
                            keystroke.clone(),
                            &dispatch_path,
                        )
                    });
                } else if text_replayed {
                    match_result = self.rendered_frame.dispatch_tree.dispatch_key(
                        SmallVec::new(),
                        keystroke.clone(),
                        &dispatch_path,
                    );
                }
            }
        }

        if !match_result.pending.is_empty() {
            let previous_timeout = currently_pending.timeout.take();
            currently_pending.held = held[held.len() - match_result.pending.len()..]
                .iter()
                .copied()
                .collect();
            currently_pending.keystrokes = match_result.pending;
            currently_pending.focus = self.focus;

            let text_input_requires_timeout = event
                .downcast_ref::<KeyDownEvent>()
                .filter(|key_down| key_down.keystroke.key_char.is_some())
                .and_then(|_| self.platform_window.take_input_handler())
                .map_or(false, |mut input_handler| {
                    let accepts = input_handler.accepts_text_input(self, cx);
                    self.platform_window.set_input_handler(input_handler);
                    accepts
                });

            let needs_timeout = previous_timeout.is_some()
                || match_result.key_text_action.is_some()
                || match_result.pending_has_binding
                || text_input_requires_timeout;
            currently_pending.timeout = if needs_timeout {
                match previous_timeout {
                    Some(mut timeout) if timeout.is_paused() => {
                        timeout.reset_duration(PENDING_INPUT_TIMEOUT);
                        Some(timeout)
                    }
                    previous_timeout => {
                        drop(previous_timeout);
                        Some(self.new_pending_input_timeout(PENDING_INPUT_TIMEOUT, cx))
                    }
                }
            } else {
                None
            };
            self.pending_input = Some(currently_pending);
            self.pending_input_changed(cx);
            cx.propagate_event = false;
            return;
        }

        // Interceptors or replayed actions may have changed whether the input handler accepts text.
        let input_preference = self.input_preference(event, cx);
        if input_preference == InputPreference::KeyBindings {
            if self.dispatch_key_actions(
                node_id,
                &keystroke,
                &match_result,
                event
                    .downcast_ref::<KeyDownEvent>()
                    .is_some_and(|event| event.is_held),
                cx,
            ) {
                return;
            }
            if match_result.key_text_action.is_some() {
                if self.invalidator.is_dirty() {
                    self.draw(cx).clear(cx);
                }
                node_id = self.focus_node_id_in_rendered_frame(self.focus);
                dispatch_path = self.rendered_frame.dispatch_tree.dispatch_path(node_id);
            }
        }

        self.finish_dispatch_key_event(
            event,
            Some(&keystroke),
            input_preference,
            dispatch_path,
            match_result.context_stack,
            cx,
        );
        self.pending_input_changed(cx);
    }

    fn new_pending_input_timeout(&self, duration: Duration, cx: &App) -> PendingInputTimeout {
        let (started_at, task) = self.start_pending_input_timeout(duration, cx);
        PendingInputTimeout {
            duration,
            remaining: duration,
            state: PendingInputTimeoutState::Running { started_at, task },
        }
    }

    fn start_pending_input_timeout(&self, remaining: Duration, cx: &App) -> (Instant, Task<()>) {
        let started_at = cx.background_executor().now();
        let task = self.spawn(cx, async move |cx| {
            cx.background_executor.timer(remaining).await;
            cx.update(move |window, cx| {
                let Some(currently_pending) = window
                    .pending_input
                    .take()
                    .filter(|pending| pending.focus == window.focus)
                else {
                    return;
                };

                let node_id = window.focus_node_id_in_rendered_frame(window.focus);
                let dispatch_path = window.rendered_frame.dispatch_tree.dispatch_path(node_id);

                let to_replay = window
                    .rendered_frame
                    .dispatch_tree
                    .flush_dispatch(currently_pending.keystrokes, &dispatch_path);

                window.pending_input_changed(cx);
                window.replay_pending_input(to_replay, &currently_pending.held, cx);
            })
            .log_err();
        });
        (started_at, task)
    }

    fn finish_dispatch_key_event(
        &mut self,
        event: &dyn Any,
        recognized_keystroke: Option<&Keystroke>,
        input_preference: InputPreference,
        dispatch_path: SmallVec<[DispatchNodeId; 32]>,
        context_stack: Vec<KeyContext>,
        cx: &mut App,
    ) {
        self.dispatch_key_down_up_event(event, &dispatch_path, cx);
        if !cx.propagate_event {
            return;
        }

        self.dispatch_modifiers_changed_event(event, &dispatch_path, cx);
        if !cx.propagate_event {
            return;
        }

        if let Some(keystroke) = recognized_keystroke {
            self.dispatch_keystroke_observers(keystroke, input_preference, None, context_stack, cx);
        }
    }

    pub(crate) fn pending_input_changed(&mut self, cx: &mut App) {
        self.pending_input_observers
            .clone()
            .retain(&(), |callback| callback(self, cx));
    }

    fn defer_pending_input_changed(&self, cx: &mut App) {
        // Avoid re-entrant entity updates by deferring observer notifications to the end of the
        // current effect cycle, and only for this window.
        let window_handle = self.handle;
        cx.defer(move |cx| {
            window_handle
                .update(cx, |_, window, cx| {
                    window.pending_input_changed(cx);
                })
                .ok();
        });
    }

    fn dispatch_key_down_up_event(
        &mut self,
        event: &dyn Any,
        dispatch_path: &SmallVec<[DispatchNodeId; 32]>,
        cx: &mut App,
    ) {
        // Capture phase
        for node_id in dispatch_path {
            let node = self.rendered_frame.dispatch_tree.node(*node_id);

            for key_listener in node.key_listeners.clone() {
                key_listener(event, DispatchPhase::Capture, self, cx);
                if !cx.propagate_event {
                    return;
                }
            }
        }

        // Bubble phase
        for node_id in dispatch_path.iter().rev() {
            // Handle low level key events
            let node = self.rendered_frame.dispatch_tree.node(*node_id);
            for key_listener in node.key_listeners.clone() {
                key_listener(event, DispatchPhase::Bubble, self, cx);
                if !cx.propagate_event {
                    return;
                }
            }
        }
    }

    fn dispatch_modifiers_changed_event(
        &mut self,
        event: &dyn Any,
        dispatch_path: &SmallVec<[DispatchNodeId; 32]>,
        cx: &mut App,
    ) {
        let Some(event) = event.downcast_ref::<ModifiersChangedEvent>() else {
            return;
        };
        for node_id in dispatch_path.iter().rev() {
            let node = self.rendered_frame.dispatch_tree.node(*node_id);
            for listener in node.modifiers_changed_listeners.clone() {
                listener(event, self, cx);
                if !cx.propagate_event {
                    return;
                }
            }
        }
    }

    /// Determine whether a potential multi-stroke key binding is in progress on this window.
    pub fn has_pending_keystrokes(&self) -> bool {
        self.pending_input().is_some()
    }

    #[cfg(test)]
    pub(crate) fn pending_input_is_none(&self) -> bool {
        self.pending_input.is_none()
    }

    pub(crate) fn clear_pending_keystrokes(&mut self, cx: &mut App) {
        if self.pending_input.take().is_some() {
            self.defer_pending_input_changed(cx);
        }
    }

    /// Returns pending input that can still complete a multi-stroke key binding. Input left over
    /// from a previous focus can never complete one.
    pub fn pending_input(&self) -> Option<PendingInputStatus<'_>> {
        self.pending_input
            .as_ref()
            .filter(|pending_input| pending_input.focus == self.focus)
            .map(|pending_input| PendingInputStatus {
                keystrokes: pending_input.keystrokes.as_slice(),
                timeout: pending_input
                    .timeout
                    .as_ref()
                    .map(PendingInputTimeout::status),
            })
    }

    /// Pauses or resumes the current pending input timeout on behalf of `owner`.
    ///
    /// A paused timeout resumes automatically if `owner` is released. Returns whether the timeout
    /// state changed. A timeout paused by one owner cannot be resumed by another.
    pub fn set_pending_input_timeout_paused<T: 'static>(
        &mut self,
        owner: &Entity<T>,
        paused: bool,
        cx: &mut App,
    ) -> bool {
        let owner_id = owner.entity_id();
        if !paused {
            return self.resume_pending_input_timeout(owner_id, cx);
        }

        let timeout = self
            .pending_input
            .as_ref()
            .filter(|pending_input| pending_input.focus == self.focus)
            .and_then(|pending_input| pending_input.timeout.as_ref());
        let Some(timeout) = timeout else {
            return false;
        };
        if timeout.is_paused() {
            return false;
        }

        let release_subscription = self.observe_release(owner, cx, move |_, window, cx| {
            window.resume_pending_input_timeout(owner_id, cx);
        });
        let now = cx.background_executor().now();
        let changed = self
            .pending_input
            .as_mut()
            .filter(|pending_input| pending_input.focus == self.focus)
            .and_then(|pending_input| pending_input.timeout.as_mut())
            .is_some_and(|timeout| {
                timeout.pause(
                    PendingInputTimeoutPause {
                        owner_id,
                        _release_subscription: release_subscription,
                    },
                    now,
                )
            });

        if changed {
            self.defer_pending_input_changed(cx);
        }
        changed
    }

    fn resume_pending_input_timeout(&mut self, owner_id: EntityId, cx: &mut App) -> bool {
        let Some(remaining) = self
            .pending_input
            .as_ref()
            .and_then(|pending_input| pending_input.timeout.as_ref())
            .filter(|timeout| timeout.pause_owner_id() == Some(owner_id))
            .map(|timeout| timeout.remaining)
        else {
            return false;
        };

        let (started_at, task) = self.start_pending_input_timeout(remaining, cx);
        let changed = self
            .pending_input
            .as_mut()
            .and_then(|pending_input| pending_input.timeout.as_mut())
            .is_some_and(|timeout| timeout.resume(owner_id, started_at, task));

        if changed {
            self.defer_pending_input_changed(cx);
        }
        changed
    }

    /// Returns the currently pending input keystrokes that might result in a multi-stroke key binding.
    pub fn pending_input_keystrokes(&self) -> Option<&[Keystroke]> {
        self.pending_input()
            .map(|pending_input| pending_input.keystrokes())
    }

    fn produced_key_text(keystroke: &Keystroke) -> Option<&str> {
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return None;
        }
        if let Some(text) = keystroke.key_char.as_deref() {
            return (!text.is_empty() && text.chars().all(|character| !character.is_control()))
                .then_some(text);
        }
        let text = keystroke.key.as_str();
        let mut characters = text.chars();
        let character = characters.next()?;
        (characters.next().is_none() && !character.is_control()).then_some(text)
    }

    fn resolve_key_text(
        &self,
        keystroke: &Keystroke,
        path: &SmallVec<[DispatchNodeId; 32]>,
    ) -> Option<crate::DispatchResult> {
        let text = Self::produced_key_text(keystroke)?;
        let node = self
            .focus
            .and_then(|focus| self.rendered_frame.dispatch_tree.focusable_node_id(focus))?;
        let map = self.rendered_frame.dispatch_tree.key_text_mapper(node)?;
        let action = map(text)?;
        Some(
            self.rendered_frame
                .dispatch_tree
                .dispatch_key_text(keystroke.clone(), path, action),
        )
    }

    /// Preflight is side-effect free for unregistered or rejected text. Only an
    /// accepting exact owner opts into rebuilding after interceptor changes.
    fn prepare_key_text(
        &mut self,
        keystroke: &Keystroke,
        cx: &mut App,
    ) -> Option<(
        DispatchNodeId,
        SmallVec<[DispatchNodeId; 32]>,
        Option<crate::DispatchResult>,
    )> {
        let node = self
            .focus
            .and_then(|focus| self.rendered_frame.dispatch_tree.focusable_node_id(focus))?;
        let path = self.rendered_frame.dispatch_tree.dispatch_path(node);
        let resolved = self.resolve_key_text(keystroke, &path)?;
        if !self.invalidator.is_dirty() {
            return Some((node, path, Some(resolved)));
        }
        self.draw(cx).clear(cx);
        let node = self.focus_node_id_in_rendered_frame(self.focus);
        let path = self.rendered_frame.dispatch_tree.dispatch_path(node);
        let resolved = self.resolve_key_text(keystroke, &path);
        Some((node, path, resolved))
    }

    fn dispatch_key_actions(
        &mut self,
        mut node_id: DispatchNodeId,
        keystroke: &Keystroke,
        resolved: &crate::DispatchResult,
        is_held: bool,
        cx: &mut App,
    ) -> bool {
        let mut actions: SmallVec<[(&dyn Action, Option<FocusId>); 4]> = resolved
            .bindings
            .iter()
            .map(|binding| (binding.action.as_ref(), None))
            .collect();
        if let Some((index, action, owner)) = &resolved.key_text_action {
            actions.insert(*index, (action.as_ref(), Some(*owner)));
        }
        for (action, owner) in actions {
            let refreshed_action;
            let mut contexts = None;
            let action = if let Some(owner) = owner {
                if self.focus != Some(owner) {
                    continue;
                }
                if self.invalidator.is_dirty() {
                    self.draw(cx).clear(cx);
                }
                node_id = self.focus_node_id_in_rendered_frame(self.focus);
                let Some(node) = self
                    .focus
                    .filter(|focus| *focus == owner)
                    .and_then(|focus| self.rendered_frame.dispatch_tree.focusable_node_id(focus))
                else {
                    continue;
                };
                let Some(map) = self.rendered_frame.dispatch_tree.key_text_mapper(node) else {
                    continue;
                };
                let Some(text) = Self::produced_key_text(keystroke) else {
                    continue;
                };
                let Some(current_action) = map(text) else {
                    continue;
                };
                refreshed_action = current_action;
                node_id = node;
                contexts = Some(
                    self.rendered_frame
                        .dispatch_tree
                        .dispatch_path(node)
                        .iter()
                        .filter_map(|node| {
                            self.rendered_frame
                                .dispatch_tree
                                .node(*node)
                                .context
                                .clone()
                        })
                        .collect(),
                );
                refreshed_action.as_ref()
            } else {
                action
            };
            self.dispatch_action_on_node_with_invocation(
                node_id,
                action,
                ActionInvocation::from_key(is_held),
                cx,
            );
            if !cx.propagate_event {
                self.dispatch_keystroke_observers(
                    keystroke,
                    InputPreference::KeyBindings,
                    Some(action),
                    contexts.unwrap_or_else(|| resolved.context_stack.clone()),
                    cx,
                );
                self.pending_input_changed(cx);
                return true;
            }
        }
        false
    }

    fn dispatch_replayed_bindings(
        &mut self,
        node_id: DispatchNodeId,
        keystroke: &Keystroke,
        bindings: &[KeyBinding],
        is_held: bool,
        cx: &mut App,
    ) -> bool {
        for binding in bindings {
            self.dispatch_action_on_node_with_invocation(
                node_id,
                binding.action.as_ref(),
                ActionInvocation::from_key(is_held),
                cx,
            );
            if !cx.propagate_event {
                self.dispatch_keystroke_observers(
                    keystroke,
                    InputPreference::KeyBindings,
                    Some(binding.action.as_ref()),
                    Vec::default(),
                    cx,
                );
                return true;
            }
        }
        false
    }

    fn replay_pending_input(
        &mut self,
        replays: SmallVec<[Replay; 1]>,
        held: &[bool],
        cx: &mut App,
    ) -> bool {
        let mut node_id = self.focus_node_id_in_rendered_frame(self.focus);
        let mut path = self.rendered_frame.dispatch_tree.dispatch_path(node_id);
        let mut text_replayed = false;
        let mut replayed = 0;
        'replay: for replay in replays {
            replayed += replay.sequence_len;
            let is_held = held[replayed - 1];
            let event = KeyDownEvent {
                keystroke: replay.keystroke.clone(),
                is_held,
                prefer_character_input: true,
            };
            if text_replayed {
                if self.invalidator.is_dirty() {
                    self.draw(cx).clear(cx);
                }
                node_id = self.focus_node_id_in_rendered_frame(self.focus);
                path = self.rendered_frame.dispatch_tree.dispatch_path(node_id);
            }
            cx.propagate_event = true;
            if replay.sequence_len > 1
                && self.dispatch_replayed_bindings(
                    node_id,
                    &replay.keystroke,
                    &replay.bindings,
                    is_held,
                    cx,
                )
            {
                continue 'replay;
            }
            let prepared = if self.input_preference(&event, cx) == InputPreference::KeyBindings {
                self.prepare_key_text(&replay.keystroke, cx)
            } else {
                None
            };
            let mapped = if let Some((current, current_path, resolved)) = prepared {
                text_replayed = true;
                node_id = current;
                path = current_path;
                resolved
            } else {
                None
            };
            if let Some(mut resolved) = mapped {
                // A replayed prefix has completed chord resolution already.
                resolved.pending.clear();
                if replay.sequence_len > 1 {
                    // The completed sequence was dispatched above. A propagated
                    // completion may offer its final key text, never its bindings twice.
                    resolved.bindings.clear();
                    if let Some((index, _, _)) = &mut resolved.key_text_action {
                        *index = 0;
                    }
                }
                if self.dispatch_key_actions(node_id, &replay.keystroke, &resolved, is_held, cx) {
                    continue 'replay;
                }
                if self.invalidator.is_dirty() {
                    self.draw(cx).clear(cx);
                }
                node_id = self.focus_node_id_in_rendered_frame(self.focus);
                path = self.rendered_frame.dispatch_tree.dispatch_path(node_id);
            } else if replay.sequence_len == 1
                && self.dispatch_replayed_bindings(
                    node_id,
                    &replay.keystroke,
                    &replay.bindings,
                    is_held,
                    cx,
                )
            {
                continue 'replay;
            }
            self.dispatch_key_down_up_event(&event, &path, cx);
            if !cx.propagate_event {
                continue 'replay;
            }
            if let Some(input) = replay.keystroke.key_char.as_ref().cloned()
                && let Some(mut handler) = self.platform_window.take_input_handler()
            {
                handler.dispatch_input(&input, self, cx);
                text_replayed = true;
                self.platform_window.set_input_handler(handler);
            }
        }
        text_replayed
    }

    fn focus_node_id_in_rendered_frame(&self, focus_id: Option<FocusId>) -> DispatchNodeId {
        focus_id
            .and_then(|focus_id| {
                self.rendered_frame
                    .dispatch_tree
                    .focusable_node_id(focus_id)
            })
            .unwrap_or_else(|| self.rendered_frame.dispatch_tree.root_node_id())
    }

    fn dispatch_action_on_node(
        &mut self,
        node_id: DispatchNodeId,
        action: &dyn Action,
        cx: &mut App,
    ) {
        self.dispatch_action_on_node_with_invocation(
            node_id,
            action,
            ActionInvocation::Programmatic,
            cx,
        );
    }

    /// Returns the current action's origin only while an action handler is executing.
    /// Nested programmatic dispatch temporarily reports Programmatic, then restores its caller.
    pub fn action_invocation(&self) -> Option<ActionInvocation> {
        self.action_invocation
    }

    fn dispatch_action_on_node_with_invocation(
        &mut self,
        node_id: DispatchNodeId,
        action: &dyn Action,
        invocation: ActionInvocation,
        cx: &mut App,
    ) {
        let previous = self.action_invocation.replace(invocation);
        self.dispatch_action_on_node_inner(node_id, action, cx);

        if !cx.propagate_event
            && cx.cursor_hide_mode == CursorHideMode::OnTypingAndAction
            && self.last_input_was_keyboard()
        {
            cx.platform.hide_cursor_until_mouse_moves();
        }
        self.action_invocation = previous;
    }

    fn dispatch_action_on_node_inner(
        &mut self,
        node_id: DispatchNodeId,
        action: &dyn Action,
        cx: &mut App,
    ) {
        let dispatch_path = self.rendered_frame.dispatch_tree.dispatch_path(node_id);

        // Capture phase for global actions.
        cx.propagate_event = true;
        if let Some(mut global_listeners) = cx
            .global_action_listeners
            .remove(&action.as_any().type_id())
        {
            for listener in &global_listeners {
                #[cfg(feature = "profiler")]
                self.window_profiler.begin_action_handler(action, cx);
                listener(action.as_any(), DispatchPhase::Capture, cx);
                #[cfg(feature = "profiler")]
                self.window_profiler.end_action_handler();
                if !cx.propagate_event {
                    break;
                }
            }

            global_listeners.extend(
                cx.global_action_listeners
                    .remove(&action.as_any().type_id())
                    .unwrap_or_default(),
            );

            cx.global_action_listeners
                .insert(action.as_any().type_id(), global_listeners);
        }

        if !cx.propagate_event {
            return;
        }

        // Capture phase for window actions.
        for node_id in &dispatch_path {
            let node = self.rendered_frame.dispatch_tree.node(*node_id);
            for DispatchActionListener {
                action_type,
                listener,
            } in node.action_listeners.clone()
            {
                let any_action = action.as_any();
                if action_type == any_action.type_id() {
                    #[cfg(feature = "profiler")]
                    self.window_profiler.begin_action_handler(action, cx);
                    listener(any_action, DispatchPhase::Capture, self, cx);
                    #[cfg(feature = "profiler")]
                    self.window_profiler.end_action_handler();

                    if !cx.propagate_event {
                        return;
                    }
                }
            }
        }

        // Bubble phase for window actions.
        for node_id in dispatch_path.iter().rev() {
            let node = self.rendered_frame.dispatch_tree.node(*node_id);
            for DispatchActionListener {
                action_type,
                listener,
            } in node.action_listeners.clone()
            {
                let any_action = action.as_any();
                if action_type == any_action.type_id() {
                    cx.propagate_event = false; // Actions stop propagation by default during the bubble phase
                    #[cfg(feature = "profiler")]
                    self.window_profiler.begin_action_handler(action, cx);
                    listener(any_action, DispatchPhase::Bubble, self, cx);
                    #[cfg(feature = "profiler")]
                    self.window_profiler.end_action_handler();

                    if !cx.propagate_event {
                        return;
                    }
                }
            }
        }

        // Window-wide declarations run only after the actual focused path propagates.
        for DispatchActionListener {
            action_type,
            listener,
        } in self.rendered_frame.dispatch_tree.window_action_listeners()
        {
            if action_type == action.as_any().type_id() {
                cx.propagate_event = false;
                #[cfg(feature = "profiler")]
                self.window_profiler.begin_action_handler(action, cx);
                listener(action.as_any(), DispatchPhase::Bubble, self, cx);
                #[cfg(feature = "profiler")]
                self.window_profiler.end_action_handler();
                if !cx.propagate_event {
                    return;
                }
            }
        }

        // Bubble phase for global actions.
        if let Some(mut global_listeners) = cx
            .global_action_listeners
            .remove(&action.as_any().type_id())
        {
            for listener in global_listeners.iter().rev() {
                cx.propagate_event = false; // Actions stop propagation by default during the bubble phase

                #[cfg(feature = "profiler")]
                self.window_profiler.begin_action_handler(action, cx);
                listener(action.as_any(), DispatchPhase::Bubble, cx);
                #[cfg(feature = "profiler")]
                self.window_profiler.end_action_handler();
                if !cx.propagate_event {
                    break;
                }
            }

            global_listeners.extend(
                cx.global_action_listeners
                    .remove(&action.as_any().type_id())
                    .unwrap_or_default(),
            );

            cx.global_action_listeners
                .insert(action.as_any().type_id(), global_listeners);
        }
    }

    /// Register the given handler to be invoked whenever the global of the given type
    /// is updated.
    pub fn observe_global<G: Global>(
        &mut self,
        cx: &mut App,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        let window_handle = self.handle;
        let (subscription, activate) = cx.global_observers.insert(
            TypeId::of::<G>(),
            Box::new(move |cx| {
                window_handle
                    .update(cx, |_, window, cx| f(window, cx))
                    .is_ok()
            }),
        );
        cx.defer(move |_| activate());
        subscription
    }

    /// Focus the current window and bring it to the foreground at the platform level.
    pub fn activate_window(&self) {
        self.platform_window.activate();
    }

    /// Requests that the operating system draw attention to this window.
    pub fn request_attention(&self) {
        self.platform_window.request_attention();
    }

    /// Minimize the current window at the platform level.
    pub fn minimize_window(&self) {
        self.platform_window.minimize();
    }

    /// Toggle full screen status on the current window at the platform level.
    pub fn toggle_fullscreen(&self) {
        self.platform_window.toggle_fullscreen();
    }

    /// Toggle simple (borderless) fullscreen, where the window covers the entire
    /// screen including the menu bar and, on notched displays, the area around the
    /// notch. Unlike [`Window::toggle_fullscreen`], this does not move the window
    /// into its own Mission Control space. Only has an effect on macOS.
    pub fn toggle_simple_fullscreen(&self) {
        self.platform_window.toggle_simple_fullscreen();
    }

    /// Updates the IME panel position suggestions for languages like japanese, chinese.
    pub fn invalidate_character_coordinates(&self) {
        self.on_next_frame(|window, cx| {
            if let Some(mut input_handler) = window.platform_window.take_input_handler() {
                if let Some(bounds) = input_handler.selected_bounds(window, cx) {
                    window.platform_window.update_ime_position(bounds);
                }
                window.platform_window.set_input_handler(input_handler);
            }
        });
    }

    /// Present a platform dialog.
    /// The provided message will be presented, along with buttons for each answer.
    /// When a button is clicked, the returned Receiver will receive the index of the clicked button.
    pub fn prompt<T>(
        &mut self,
        level: PromptLevel,
        message: &str,
        detail: Option<&str>,
        answers: &[T],
        cx: &mut App,
    ) -> oneshot::Receiver<usize>
    where
        T: Clone + Into<PromptButton>,
    {
        let prompt_builder = cx.prompt_builder.take();
        let Some(prompt_builder) = prompt_builder else {
            unreachable!("Re-entrant window prompting is not supported by GPUI");
        };

        let answers = answers
            .iter()
            .map(|answer| answer.clone().into())
            .collect::<Vec<_>>();

        let receiver = match &prompt_builder {
            PromptBuilder::Default => self
                .platform_window
                .prompt(level, message, detail, &answers)
                .unwrap_or_else(|| {
                    self.build_custom_prompt(&prompt_builder, level, message, detail, &answers, cx)
                }),
            PromptBuilder::Custom(_) => {
                self.build_custom_prompt(&prompt_builder, level, message, detail, &answers, cx)
            }
        };

        cx.prompt_builder = Some(prompt_builder);

        receiver
    }

    fn build_custom_prompt(
        &mut self,
        prompt_builder: &PromptBuilder,
        level: PromptLevel,
        message: &str,
        detail: Option<&str>,
        answers: &[PromptButton],
        cx: &mut App,
    ) -> oneshot::Receiver<usize> {
        let (sender, receiver) = oneshot::channel();
        let handle = PromptHandle::new(sender);
        let handle = (prompt_builder)(level, message, detail, answers, handle, self, cx);
        self.prompt = Some(handle);
        receiver
    }

    /// Returns whether a prompt rendered by GPUI is currently active in this window.
    ///
    /// This is only true for prompts rendered in the window (see
    /// [`App::set_prompt_builder`]), not for platform-native prompt dialogs.
    pub fn has_active_prompt(&self) -> bool {
        self.prompt.is_some()
    }

    /// Returns the current context stack.
    pub fn context_stack(&self) -> Vec<KeyContext> {
        let node_id = self.focus_node_id_in_rendered_frame(self.focus);
        let dispatch_tree = &self.rendered_frame.dispatch_tree;
        dispatch_tree.contexts_for_path(&dispatch_tree.dispatch_path(node_id))
    }

    /// Returns all available actions for the focused element.
    pub fn available_actions(&self, cx: &App) -> Vec<Box<dyn Action>> {
        let node_id = self.focus_node_id_in_rendered_frame(self.focus);
        let mut actions = self.rendered_frame.dispatch_tree.available_actions(node_id);
        for action_type in cx.global_action_listeners.keys() {
            if let Err(ix) = actions.binary_search_by_key(action_type, |a| a.as_any().type_id()) {
                let action = cx.actions.build_action_type(action_type).ok();
                if let Some(action) = action {
                    actions.insert(ix, action);
                }
            }
        }
        actions
    }

    /// Returns key bindings that invoke an action on the currently focused element. Bindings are
    /// returned in the order they were added. For display, the last binding should take precedence.
    pub fn bindings_for_action(&self, action: &dyn Action) -> Vec<KeyBinding> {
        self.rendered_frame
            .dispatch_tree
            .bindings_for_action(action, &self.context_stack())
    }

    /// Returns the highest precedence key binding that invokes an action on the currently focused
    /// element. This is more efficient than getting the last result of `bindings_for_action`.
    pub fn highest_precedence_binding_for_action(&self, action: &dyn Action) -> Option<KeyBinding> {
        self.rendered_frame
            .dispatch_tree
            .highest_precedence_binding_for_action(action, &self.context_stack())
    }

    /// Returns the key bindings for an action in a context.
    pub fn bindings_for_action_in_context(
        &self,
        action: &dyn Action,
        context: KeyContext,
    ) -> Vec<KeyBinding> {
        let dispatch_tree = &self.rendered_frame.dispatch_tree;
        dispatch_tree.bindings_for_action(
            action,
            &dispatch_tree.contexts_with_window_actions(vec![context]),
        )
    }

    /// Returns the highest precedence key binding for an action in a context. This is more
    /// efficient than getting the last result of `bindings_for_action_in_context`.
    pub fn highest_precedence_binding_for_action_in_context(
        &self,
        action: &dyn Action,
        context: KeyContext,
    ) -> Option<KeyBinding> {
        let dispatch_tree = &self.rendered_frame.dispatch_tree;
        dispatch_tree.highest_precedence_binding_for_action(
            action,
            &dispatch_tree.contexts_with_window_actions(vec![context]),
        )
    }

    /// Returns any bindings that would invoke an action on the given focus handle if it were
    /// focused. Bindings are returned in the order they were added. For display, the last binding
    /// should take precedence.
    pub fn bindings_for_action_in(
        &self,
        action: &dyn Action,
        focus_handle: &FocusHandle,
    ) -> Vec<KeyBinding> {
        let dispatch_tree = &self.rendered_frame.dispatch_tree;
        let Some(context_stack) = self.context_stack_for_focus_handle(focus_handle) else {
            return vec![];
        };
        dispatch_tree.bindings_for_action(action, &context_stack)
    }

    /// Returns the highest precedence key binding that would invoke an action on the given focus
    /// handle if it were focused. This is more efficient than getting the last result of
    /// `bindings_for_action_in`.
    pub fn highest_precedence_binding_for_action_in(
        &self,
        action: &dyn Action,
        focus_handle: &FocusHandle,
    ) -> Option<KeyBinding> {
        let dispatch_tree = &self.rendered_frame.dispatch_tree;
        let context_stack = self.context_stack_for_focus_handle(focus_handle)?;
        dispatch_tree.highest_precedence_binding_for_action(action, &context_stack)
    }

    /// Find the bindings that can follow the current input sequence for the current context stack.
    pub fn possible_bindings_for_input(&self, input: &[Keystroke]) -> Vec<KeyBinding> {
        self.rendered_frame
            .dispatch_tree
            .possible_next_bindings_for_input(input, &self.context_stack())
    }

    fn context_stack_for_focus_handle(
        &self,
        focus_handle: &FocusHandle,
    ) -> Option<Vec<KeyContext>> {
        let dispatch_tree = &self.rendered_frame.dispatch_tree;
        let node_id = dispatch_tree.focusable_node_id(focus_handle.id)?;
        let context_stack = dispatch_tree.contexts_for_path(&dispatch_tree.dispatch_path(node_id));
        Some(context_stack)
    }

    /// Returns a generic event listener that invokes the given listener with the view and context associated with the given view handle.
    pub fn listener_for<T: 'static, E>(
        &self,
        view: &Entity<T>,
        f: impl Fn(&mut T, &E, &mut Window, &mut Context<T>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let view = view.downgrade();
        move |e: &E, window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| f(view, e, window, cx)).ok();
        }
    }

    /// Returns a generic handler that invokes the given handler with the view and context associated with the given view handle.
    pub fn handler_for<E: 'static, Callback: Fn(&mut E, &mut Window, &mut Context<E>) + 'static>(
        &self,
        entity: &Entity<E>,
        f: Callback,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let entity = entity.downgrade();
        move |window: &mut Window, cx: &mut App| {
            entity.update(cx, |entity, cx| f(entity, window, cx)).ok();
        }
    }

    /// Register a callback that can interrupt the closing of the current window based the returned boolean.
    /// If the callback returns false, the window won't be closed.
    pub fn on_window_should_close(
        &self,
        cx: &App,
        f: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) {
        let mut cx = self.to_async(cx);
        self.platform_window.on_should_close(Box::new(move || {
            cx.update(|window, cx| f(window, cx)).unwrap_or(true)
        }))
    }

    /// Register an action listener on this node for the next frame. The type of action
    /// is determined by the first parameter of the given listener. When the next frame is rendered
    /// the listener will be cleared.
    ///
    /// This is a fairly low-level method, so prefer using action handlers on elements unless you have
    /// a specific need to register a listener yourself.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn on_action(
        &mut self,
        action_type: TypeId,
        listener: impl Fn(&dyn Any, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        if self.is_content_inert() {
            return;
        }
        self.invalidator.debug_assert_paint();

        self.next_frame
            .dispatch_tree
            .on_action(action_type, Rc::new(listener));
    }

    /// Declares a window-wide bubbling action handler owned by the current dispatch node.
    /// The single context identifier participates below all focused-path contexts.
    /// Focused and ancestor handlers retain precedence; this listener runs only if they
    /// propagate. Declarations follow cached/deferred node reuse and disappear with their
    /// owner. Call during paint; inert content does not declare window actions.
    pub fn on_window_action<A: Action>(
        &mut self,
        key_context: &'static str,
        listener: impl Fn(&A, &mut Window, &mut App) + 'static,
    ) {
        if self.is_content_inert() {
            return;
        }
        self.invalidator.debug_assert_paint();
        assert!(
            !key_context.is_empty()
                && key_context
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '-'),
            "window action context must be a single identifier: {key_context:?}"
        );
        self.next_frame.dispatch_tree.on_window_action(
            key_context,
            DispatchActionListener {
                action_type: TypeId::of::<A>(),
                listener: Rc::new(move |action, _, window, cx| {
                    listener(
                        action
                            .downcast_ref::<A>()
                            .expect("registered window action type must match"),
                        window,
                        cx,
                    )
                }),
            },
        );
    }

    /// Register a capturing action listener on this node for the next frame if the condition is true.
    /// The type of action is determined by the first parameter of the given listener. When the next
    /// frame is rendered the listener will be cleared.
    ///
    /// This is a fairly low-level method, so prefer using action handlers on elements unless you have
    /// a specific need to register a listener yourself.
    ///
    /// This method should only be called as part of the paint phase of element drawing.
    pub fn on_action_when(
        &mut self,
        condition: bool,
        action_type: TypeId,
        listener: impl Fn(&dyn Any, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        if self.is_content_inert() {
            return;
        }
        self.invalidator.debug_assert_paint();

        if condition {
            self.next_frame
                .dispatch_tree
                .on_action(action_type, Rc::new(listener));
        }
    }

    /// Read information about the GPU backing this window.
    /// Currently returns None on Mac and Windows.
    pub fn gpu_specs(&self) -> Option<GpuSpecs> {
        self.platform_window.gpu_specs()
    }

    /// Perform titlebar double-click action.
    /// This is macOS specific.
    pub fn titlebar_double_click(&self) {
        self.platform_window
            .titlebar_double_click(self.is_resizable, self.is_minimizable);
    }

    /// Gets the window's title at the platform level.
    /// This is macOS specific.
    pub fn window_title(&self) -> String {
        self.platform_window.get_title()
    }

    /// Returns a list of all tabbed windows and their titles.
    /// This is macOS specific.
    pub fn tabbed_windows(&self) -> Option<Vec<SystemWindowTab>> {
        self.platform_window.tabbed_windows()
    }

    /// Returns the tab bar visibility.
    /// This is macOS specific.
    pub fn tab_bar_visible(&self) -> bool {
        self.platform_window.tab_bar_visible()
    }

    /// Merges all open windows into a single tabbed window.
    /// This is macOS specific.
    pub fn merge_all_windows(&self) {
        self.platform_window.merge_all_windows()
    }

    /// Moves the tab to a new containing window.
    /// This is macOS specific.
    pub fn move_tab_to_new_window(&self) {
        self.platform_window.move_tab_to_new_window()
    }

    /// Shows or hides the window tab overview.
    /// This is macOS specific.
    pub fn toggle_window_tab_overview(&self) {
        self.platform_window.toggle_window_tab_overview()
    }

    /// Sets the tabbing identifier for the window.
    /// This is macOS specific.
    pub fn set_tabbing_identifier(&self, tabbing_identifier: Option<String>) {
        self.platform_window
            .set_tabbing_identifier(tabbing_identifier)
    }

    /// Request the OS to play an alert sound. On some platforms this is associated
    /// with the window, for others it's just a simple global function call.
    pub fn play_system_bell(&self) {
        self.platform_window.play_system_bell()
    }

    /// Returns whether accessibility support is enabled for this window.
    ///
    /// This is false when the app was created with [`crate::Application::new_inaccessible`].
    /// Unlike [`Self::is_a11y_active`], this does not depend on whether assistive
    /// technology is currently connected, so it can be used to gate subscriptions
    /// that are only needed for accessibility.
    pub fn is_a11y_enabled(&self) -> bool {
        self.a11y.is_enabled()
    }

    /// Returns whether accessibility features are active for this frame,
    /// i.e. whether assistive technology (such as a screen reader) is
    /// connected and an accessibility tree is being built.
    ///
    /// Use this to skip computing data during rendering that is only
    /// observable through the accessibility tree. When accessibility is
    /// activated, a redraw is forced, so gated work is recomputed before the
    /// next tree update is sent to the platform.
    ///
    /// See the [accessibility guide](crate::_accessibility) for an overview.
    pub fn is_a11y_active(&self) -> bool {
        self.a11y.is_active()
    }

    /// Debug representation of the last frame's accessibility information.
    pub fn debug_a11y_tree_json(&self) -> Option<String> {
        self.a11y.debug_tree_json()
    }

    /// Clones a node from the most recently completed accessibility frame for testing.
    #[cfg(any(test, feature = "test-support"))]
    pub fn debug_a11y_node(&self, id: accesskit::NodeId) -> Option<accesskit::Node> {
        self.a11y.debug_node(id)
    }

    /// Register a listener for an accessibility action on a specific node.
    /// The listener will be called when a screen reader requests the given
    /// action on the node identified by `node_id`.
    ///
    /// See the [accessibility guide](crate::_accessibility) for an overview.
    pub fn on_a11y_action(
        &mut self,
        node_id: accesskit::NodeId,
        action: accesskit::Action,
        listener: impl FnMut(Option<&accesskit::ActionData>, &mut Window, &mut App) + 'static,
    ) {
        if self.is_content_inert() {
            return;
        }
        self.a11y
            .action_listeners
            .entry(node_id)
            .or_default()
            .borrow_mut()
            .push((action, Box::new(listener)));
    }

    /// Activates accessibility through a test platform's registered adapter callback.
    ///
    /// The returned update is the adapter's initial response. The callback also
    /// schedules a refresh through the platform activation channel; run pending
    /// tasks and draw the next frame to observe the live accessibility tree.
    /// Returns an error for a non-test platform or when accessibility callbacks
    /// were not initialized, including windows with accessibility forced off.
    #[cfg(all(any(test, feature = "test-support"), not(target_family = "wasm")))]
    pub fn simulate_a11y_activation(&mut self) -> Result<Option<accesskit::TreeUpdate>> {
        let handle = self.handle;
        let platform = self.platform_window.as_test().ok_or_else(|| {
            anyhow!(
                "accessibility activation simulation requires a test platform for window {:?}",
                handle.window_id()
            )
        })?;
        platform.simulate_a11y_activation()
    }

    /// Dispatches a test accessibility request through the platform action path.
    #[cfg(all(any(test, feature = "test-support"), not(target_family = "wasm")))]
    pub fn simulate_a11y_action(&mut self, request: accesskit::ActionRequest, cx: &mut App) {
        self.handle_a11y_action(request, cx);
    }

    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn handle_a11y_action(&mut self, request: accesskit::ActionRequest, cx: &mut App) {
        if !self.a11y.is_action_exposed(request.target_node) {
            return;
        }
        // Take listeners out temporarily so the closures can borrow Window
        // mutably, then restore them afterward.
        if let Some(listeners) = self.a11y.action_listeners.remove(&request.target_node) {
            let extra_data = request.data.as_ref();
            let mut matched = false;
            {
                let mut handlers = listeners.borrow_mut();
                for (action, listener) in handlers.iter_mut() {
                    if *action == request.action {
                        listener(extra_data, self, cx);
                        matched = true;
                    }
                }
            }
            self.a11y
                .action_listeners
                .insert(request.target_node, listeners);
            if matched {
                return;
            }
        }

        // Fall back to built-in action handling.
        match request.action {
            accesskit::Action::Click => {
                if let Some(bounds) = self.a11y.node_bounds.get(&request.target_node).copied() {
                    let center = bounds.center();
                    let mouse_down = PlatformInput::MouseDown(crate::MouseDownEvent {
                        button: MouseButton::Left,
                        position: center,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    });
                    let mouse_up = PlatformInput::MouseUp(MouseUpEvent {
                        button: MouseButton::Left,
                        position: center,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    });
                    self.dispatch_event(mouse_down, cx);
                    self.dispatch_event(mouse_up, cx);
                }
            }
            accesskit::Action::Focus => {
                if let Some(focus_id) = self.a11y.focus_ids.get(&request.target_node).copied()
                    && let Some(handle) = FocusHandle::for_id(focus_id, &cx.focus_handles)
                {
                    self.focus(&handle, cx);
                }
            }
            accesskit::Action::Blur => {
                self.blur(cx);
            }
            _ => {
                log::debug!(
                    "Unhandled a11y action: {:?} on {:?}",
                    request.action,
                    request.target_node
                );
            }
        }
    }

    /// Toggles the inspector mode on this window.
    #[cfg(any(feature = "inspector", debug_assertions))]
    pub fn toggle_inspector(&mut self, cx: &mut App) {
        self.inspector = match self.inspector {
            None => Some(cx.new(|_| Inspector::new())),
            Some(_) => {
                self.rendered_frame.next_inspector_instance_ids = FxHashMap::default();
                self.rendered_frame.inspector_hitboxes = FxHashMap::default();
                self.next_frame.next_inspector_instance_ids = FxHashMap::default();
                self.next_frame.inspector_hitboxes = FxHashMap::default();
                None
            }
        };
        self.refresh();
    }

    /// Returns true if the window is in inspector mode.
    pub fn is_inspector_picking(&self, _cx: &App) -> bool {
        #[cfg(any(feature = "inspector", debug_assertions))]
        {
            if let Some(inspector) = &self.inspector {
                return inspector.read(_cx).is_picking();
            }
        }
        false
    }

    /// Executes the provided function with mutable access to an inspector state.
    #[cfg(any(feature = "inspector", debug_assertions))]
    pub fn with_inspector_state<T: 'static, R>(
        &mut self,
        inspector_id: Option<&crate::InspectorElementId>,
        cx: &mut App,
        f: impl FnOnce(&mut Option<T>, &mut Self) -> R,
    ) -> Option<R> {
        let inspector_id = inspector_id?;
        let inspector = self.inspector.as_ref()?;
        if inspector.read(cx).active_element_id() != Some(inspector_id) {
            return None;
        }
        let inspector = inspector.clone();
        Some(inspector.update(cx, |inspector, _cx| {
            inspector.with_active_element_state(self, f)
        }))
    }

    #[cfg(any(feature = "inspector", debug_assertions))]
    pub(crate) fn inspector_enabled(&self) -> bool {
        self.inspector.is_some()
    }

    #[cfg(any(feature = "inspector", debug_assertions))]
    pub(crate) fn build_inspector_element_id(
        &mut self,
        path: crate::InspectorElementPath,
    ) -> crate::InspectorElementId {
        self.invalidator.debug_assert_paint_or_prepaint();
        let path = Rc::new(path);
        let next_instance_id = self
            .next_frame
            .next_inspector_instance_ids
            .entry(path.clone())
            .or_insert(0);
        let instance_id = *next_instance_id;
        *next_instance_id += 1;
        crate::InspectorElementId { path, instance_id }
    }

    #[cfg(any(feature = "inspector", debug_assertions))]
    fn prepaint_inspector(&mut self, inspector_width: Pixels, cx: &mut App) -> Option<AnyElement> {
        if let Some(inspector) = self.inspector.take() {
            let mut inspector_element = AnyView::from(inspector.clone()).into_any_element();
            inspector_element.prepaint_as_root(
                point(self.viewport_size.width - inspector_width, px(0.0)),
                size(inspector_width, self.viewport_size.height).into(),
                self,
                cx,
            );
            self.inspector = Some(inspector);
            Some(inspector_element)
        } else {
            None
        }
    }

    #[cfg(any(feature = "inspector", debug_assertions))]
    fn paint_inspector(&mut self, mut inspector_element: Option<AnyElement>, cx: &mut App) {
        if let Some(mut inspector_element) = inspector_element {
            inspector_element.paint(self, cx);
        };
    }

    /// Registers a hitbox that can be used for inspector picking mode, allowing users to select and
    /// inspect UI elements by clicking on them.
    #[cfg(any(feature = "inspector", debug_assertions))]
    pub fn insert_inspector_hitbox(
        &mut self,
        hitbox_id: HitboxId,
        inspector_id: Option<&crate::InspectorElementId>,
        cx: &App,
    ) {
        self.invalidator.debug_assert_paint_or_prepaint();
        if !self.is_inspector_picking(cx) {
            return;
        }
        if let Some(inspector_id) = inspector_id {
            self.next_frame
                .inspector_hitboxes
                .insert(hitbox_id, inspector_id.clone());
        }
    }

    #[cfg(any(feature = "inspector", debug_assertions))]
    fn paint_inspector_hitbox(&mut self, cx: &App) {
        if let Some(inspector) = self.inspector.as_ref() {
            let inspector = inspector.read(cx);
            if let Some((hitbox_id, _)) = self.hovered_inspector_hitbox(inspector, &self.next_frame)
                && let Some(hitbox) = self
                    .next_frame
                    .hitboxes
                    .iter()
                    .find(|hitbox| hitbox.id == hitbox_id)
            {
                self.paint_quad(crate::fill(hitbox.bounds, crate::rgba(0x61afef4d)));
            }
        }
    }

    #[cfg(any(feature = "inspector", debug_assertions))]
    fn handle_inspector_mouse_event(&mut self, event: &dyn Any, cx: &mut App) {
        let Some(inspector) = self.inspector.clone() else {
            return;
        };
        if event.downcast_ref::<MouseMoveEvent>().is_some() {
            inspector.update(cx, |inspector, _cx| {
                if let Some((_, inspector_id)) =
                    self.hovered_inspector_hitbox(inspector, &self.rendered_frame)
                {
                    inspector.hover(inspector_id, self);
                }
            });
        } else if event.downcast_ref::<crate::MouseDownEvent>().is_some() {
            inspector.update(cx, |inspector, _cx| {
                if let Some((_, inspector_id)) =
                    self.hovered_inspector_hitbox(inspector, &self.rendered_frame)
                {
                    inspector.select(inspector_id, self);
                }
            });
        } else if let Some(event) = event.downcast_ref::<crate::ScrollEvent>() {
            // This should be kept in sync with SCROLL_LINES in x11 platform.
            const SCROLL_LINES: f32 = 3.0;
            const SCROLL_PIXELS_PER_LAYER: f32 = 36.0;
            let delta_y = event
                .delta
                .pixel_delta(px(SCROLL_PIXELS_PER_LAYER / SCROLL_LINES))
                .y;
            if let Some(inspector) = self.inspector.clone() {
                inspector.update(cx, |inspector, _cx| {
                    if let Some(depth) = inspector.pick_depth.as_mut() {
                        *depth += f32::from(delta_y) / SCROLL_PIXELS_PER_LAYER;
                        let max_depth = self.mouse_hit_test.ids.len() as f32 - 0.5;
                        if *depth < 0.0 {
                            *depth = 0.0;
                        } else if *depth > max_depth {
                            *depth = max_depth;
                        }
                        if let Some((_, inspector_id)) =
                            self.hovered_inspector_hitbox(inspector, &self.rendered_frame)
                        {
                            inspector.set_active_element_id(inspector_id, self);
                        }
                    }
                });
            }
        }
    }

    #[cfg(any(feature = "inspector", debug_assertions))]
    fn hovered_inspector_hitbox(
        &self,
        inspector: &Inspector,
        frame: &Frame,
    ) -> Option<(HitboxId, crate::InspectorElementId)> {
        if let Some(pick_depth) = inspector.pick_depth {
            let depth = (pick_depth as i64).try_into().unwrap_or(0);
            let max_skipped = self.mouse_hit_test.ids.len().saturating_sub(1);
            let skip_count = (depth as usize).min(max_skipped);
            for hitbox_id in self.mouse_hit_test.ids.iter().skip(skip_count) {
                if let Some(inspector_id) = frame.inspector_hitboxes.get(hitbox_id) {
                    return Some((*hitbox_id, inspector_id.clone()));
                }
            }
        }
        None
    }

    /// For testing: set the current modifier keys state.
    /// This does not generate any events.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }

    /// For testing: simulate a mouse move event to the given position.
    /// This dispatches the event through the normal event handling path,
    /// which will trigger hover states and tooltips.
    #[cfg(any(test, feature = "test-support"))]
    pub fn simulate_mouse_move(&mut self, position: Point<Pixels>, cx: &mut App) {
        let event = PlatformInput::MouseMove(MouseMoveEvent {
            position,
            modifiers: self.modifiers,
            pressed_button: None,
        });
        let _ = self.dispatch_event(event, cx);
    }

    #[inline(never)]
    fn take_element_state(
        &mut self,
        global_id: &GlobalElementId,
        state_type: TypeId,
    ) -> ((GlobalElementId, TypeId), Option<ElementStateBox>) {
        let key = (global_id.clone(), state_type);
        self.next_frame.accessed_element_states.push(key.clone());
        let state = self
            .next_frame
            .element_states
            .remove(&key)
            .or_else(|| self.rendered_frame.element_states.remove(&key));
        (key, state)
    }

    #[inline(never)]
    fn insert_element_state(
        &mut self,
        key: (GlobalElementId, TypeId),
        state: ElementStateBox,
    ) -> Option<ElementStateBox> {
        self.next_frame.element_states.insert(key, state)
    }

    #[inline(never)]
    fn observe_keyed_state<S: 'static>(state: &Entity<S>, current_view: EntityId, cx: &mut App) {
        cx.observe(state, move |_, cx| {
            cx.notify(current_view);
        })
        .detach();
    }
}

// #[derive(Clone, Copy, Eq, PartialEq, Hash)]
slotmap::new_key_type! {
    /// A unique identifier for a window.
    pub struct WindowId;
}

impl WindowId {
    /// Converts this window ID to a `u64`.
    pub fn as_u64(&self) -> u64 {
        self.0.as_ffi()
    }
}

impl From<u64> for WindowId {
    fn from(value: u64) -> Self {
        WindowId(slotmap::KeyData::from_ffi(value))
    }
}

/// A handle to a window with a specific root view type.
/// Note that this does not keep the window alive on its own.
#[derive(Deref, DerefMut)]
pub struct WindowHandle<V> {
    #[deref]
    #[deref_mut]
    pub(crate) any_handle: AnyWindowHandle,
    state_type: PhantomData<fn(V) -> V>,
}

impl<V> Debug for WindowHandle<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowHandle")
            .field("any_handle", &self.any_handle.id.as_u64())
            .finish()
    }
}

impl<V: 'static + Render> WindowHandle<V> {
    /// Creates a new handle from a window ID.
    /// This does not check if the root type of the window is `V`.
    pub fn new(id: WindowId) -> Self {
        WindowHandle {
            any_handle: AnyWindowHandle {
                id,
                state_type: TypeId::of::<V>(),
                root_entity_type_name: std::any::type_name::<V>(),
            },
            state_type: PhantomData,
        }
    }

    /// Get the root view out of this window.
    ///
    /// This will fail if the window is closed or if the root view's type does not match `V`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn root<C>(&self, cx: &mut C) -> Result<Entity<V>>
    where
        C: AppContext,
    {
        cx.update_window(self.any_handle, |root_view, _, _| {
            root_view
                .downcast::<V>()
                .map_err(|_| anyhow!("the type of the window's root view has changed"))
        })?
    }

    /// Updates the root view of this window.
    ///
    /// This will fail if the window has been closed or if the root view's type does not match
    pub fn update<C, R>(
        &self,
        cx: &mut C,
        update: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
    ) -> Result<R>
    where
        C: AppContext,
    {
        cx.update_window(self.any_handle, |root_view, window, cx| {
            let view = root_view
                .downcast::<V>()
                .map_err(|_| anyhow!("the type of the window's root view has changed"))?;

            Ok(view.update(cx, |view, cx| update(view, window, cx)))
        })?
    }

    /// Read the root view out of this window.
    ///
    /// This will fail if the window is closed or if the root view's type does not match `V`.
    pub fn read<'a>(&self, cx: &'a App) -> Result<&'a V> {
        let x = cx
            .windows
            .get(self.id)
            .and_then(|window| {
                window
                    .as_deref()
                    .and_then(|window| window.root.clone())
                    .map(|root_view| root_view.downcast::<V>())
            })
            .context("window not found")?
            .map_err(|_| anyhow!("the type of the window's root view has changed"))?;

        Ok(x.read(cx))
    }

    /// Read the root view out of this window, with a callback
    ///
    /// This will fail if the window is closed or if the root view's type does not match `V`.
    pub fn read_with<C, R>(&self, cx: &C, read_with: impl FnOnce(&V, &App) -> R) -> Result<R>
    where
        C: AppContext,
    {
        cx.read_window(self, |root_view, cx| read_with(root_view.read(cx), cx))
    }

    /// Read the root view pointer off of this window.
    ///
    /// This will fail if the window is closed or if the root view's type does not match `V`.
    pub fn entity<C>(&self, cx: &C) -> Result<Entity<V>>
    where
        C: AppContext,
    {
        cx.read_window(self, |root_view, _cx| root_view)
    }

    /// Check if this window is 'active'.
    ///
    /// Will return `None` if the window is closed or currently
    /// borrowed.
    pub fn is_active(&self, cx: &mut App) -> Option<bool> {
        cx.update_window(self.any_handle, |_, window, _| window.is_window_active())
            .ok()
    }
}

impl<V> Copy for WindowHandle<V> {}

impl<V> Clone for WindowHandle<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> PartialEq for WindowHandle<V> {
    fn eq(&self, other: &Self) -> bool {
        self.any_handle == other.any_handle
    }
}

impl<V> Eq for WindowHandle<V> {}

impl<V> Hash for WindowHandle<V> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.any_handle.hash(state);
    }
}

impl<V: 'static> From<WindowHandle<V>> for AnyWindowHandle {
    fn from(val: WindowHandle<V>) -> Self {
        val.any_handle
    }
}

/// A handle to a window with any root view type, which can be downcast to a window with a specific root view type.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub struct AnyWindowHandle {
    pub(crate) id: WindowId,
    state_type: TypeId,
    root_entity_type_name: &'static str,
}

impl AnyWindowHandle {
    /// Get the ID of this window.
    pub fn window_id(&self) -> WindowId {
        self.id
    }

    /// Returns the name of the window's declared root entity type.
    pub fn root_entity_type_name(&self) -> &'static str {
        self.root_entity_type_name
    }

    /// Attempt to convert this handle to a window handle with a specific root view type.
    /// If the types do not match, this will return `None`.
    pub fn downcast<T: 'static>(&self) -> Option<WindowHandle<T>> {
        if TypeId::of::<T>() == self.state_type {
            Some(WindowHandle {
                any_handle: *self,
                state_type: PhantomData,
            })
        } else {
            None
        }
    }

    /// Updates the state of the root view of this window.
    ///
    /// This will fail if the window has been closed.
    pub fn update<C, R>(
        self,
        cx: &mut C,
        update: impl FnOnce(AnyView, &mut Window, &mut App) -> R,
    ) -> Result<R>
    where
        C: AppContext,
    {
        cx.update_window(self, update)
    }

    /// Read the state of the root view of this window.
    ///
    /// This will fail if the window has been closed.
    pub fn read<T, C, R>(self, cx: &C, read: impl FnOnce(Entity<T>, &App) -> R) -> Result<R>
    where
        C: AppContext,
        T: 'static,
    {
        let view = self
            .downcast::<T>()
            .context("the type of the window's root view has changed")?;

        cx.read_window(&view, read)
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, HandleError> {
        self.platform_window.window_handle()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(
        &self,
    ) -> std::result::Result<raw_window_handle::DisplayHandle<'_>, HandleError> {
        self.platform_window.display_handle()
    }
}

/// An identifier for an [`Element`].
///
/// Can be constructed with a string, a number, or both, as well
/// as other internal representations.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum ElementId {
    /// The ID of a View element
    View(EntityId),
    /// An integer ID.
    Integer(u64),
    /// A string based ID.
    Name(SharedString),
    /// A UUID.
    Uuid(Uuid),
    /// An ID that's equated with a focus handle.
    FocusHandle(FocusId),
    /// A combination of a name and an integer.
    NamedInteger(SharedString, u64),
    /// A path.
    Path(Arc<std::path::Path>),
    /// A code location.
    CodeLocation(core::panic::Location<'static>),
    /// A labeled child of an element.
    NamedChild(Arc<ElementId>, SharedString),
    /// A byte array ID (used for text-anchors)
    OpaqueId([u8; 20]),
}

impl ElementId {
    /// Constructs an `ElementId::NamedInteger` from a name and `usize`.
    pub fn named_usize(name: impl Into<SharedString>, integer: usize) -> ElementId {
        Self::NamedInteger(name.into(), integer as u64)
    }
}

impl Display for ElementId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ElementId::View(entity_id) => write!(f, "view-{}", entity_id)?,
            ElementId::Integer(ix) => write!(f, "{}", ix)?,
            ElementId::Name(name) => write!(f, "{}", name)?,
            ElementId::FocusHandle(_) => write!(f, "FocusHandle")?,
            ElementId::NamedInteger(s, i) => write!(f, "{}-{}", s, i)?,
            ElementId::Uuid(uuid) => write!(f, "{}", uuid)?,
            ElementId::Path(path) => write!(f, "{}", path.display())?,
            ElementId::CodeLocation(location) => write!(f, "{}", location)?,
            ElementId::NamedChild(id, name) => write!(f, "{}-{}", id, name)?,
            ElementId::OpaqueId(opaque_id) => write!(f, "{:x?}", opaque_id)?,
        }

        Ok(())
    }
}

impl TryInto<SharedString> for ElementId {
    type Error = anyhow::Error;

    fn try_into(self) -> anyhow::Result<SharedString> {
        if let ElementId::Name(name) = self {
            Ok(name)
        } else {
            anyhow::bail!("element id is not string")
        }
    }
}

impl From<u64> for ElementId {
    fn from(id: u64) -> Self {
        ElementId::Integer(id)
    }
}

impl From<usize> for ElementId {
    fn from(id: usize) -> Self {
        ElementId::Integer(id as u64)
    }
}

impl From<i32> for ElementId {
    fn from(id: i32) -> Self {
        Self::Integer(id as u64)
    }
}

impl From<SharedString> for ElementId {
    fn from(name: SharedString) -> Self {
        ElementId::Name(name)
    }
}

impl From<String> for ElementId {
    fn from(name: String) -> Self {
        ElementId::Name(name.into())
    }
}

impl From<Arc<str>> for ElementId {
    fn from(name: Arc<str>) -> Self {
        ElementId::Name(name.into())
    }
}

impl From<Arc<std::path::Path>> for ElementId {
    fn from(path: Arc<std::path::Path>) -> Self {
        ElementId::Path(path)
    }
}

impl From<&'static str> for ElementId {
    fn from(name: &'static str) -> Self {
        ElementId::Name(SharedString::new_static(name))
    }
}

impl<'a> From<&'a FocusHandle> for ElementId {
    fn from(handle: &'a FocusHandle) -> Self {
        ElementId::FocusHandle(handle.id)
    }
}

impl From<(&'static str, EntityId)> for ElementId {
    fn from((name, id): (&'static str, EntityId)) -> Self {
        ElementId::NamedInteger(SharedString::new_static(name), id.as_u64())
    }
}

impl From<(&'static str, usize)> for ElementId {
    fn from((name, id): (&'static str, usize)) -> Self {
        ElementId::NamedInteger(SharedString::new_static(name), id as u64)
    }
}

impl From<(SharedString, usize)> for ElementId {
    fn from((name, id): (SharedString, usize)) -> Self {
        ElementId::NamedInteger(name, id as u64)
    }
}

impl From<(&'static str, u64)> for ElementId {
    fn from((name, id): (&'static str, u64)) -> Self {
        ElementId::NamedInteger(SharedString::new_static(name), id)
    }
}

impl From<Uuid> for ElementId {
    fn from(value: Uuid) -> Self {
        Self::Uuid(value)
    }
}

impl From<(&'static str, u32)> for ElementId {
    fn from((name, id): (&'static str, u32)) -> Self {
        ElementId::NamedInteger(SharedString::new_static(name), u64::from(id))
    }
}

impl<T: Into<SharedString>> From<(ElementId, T)> for ElementId {
    fn from((id, name): (ElementId, T)) -> Self {
        ElementId::NamedChild(Arc::new(id), name.into())
    }
}

impl From<&'static core::panic::Location<'static>> for ElementId {
    fn from(location: &'static core::panic::Location<'static>) -> Self {
        ElementId::CodeLocation(*location)
    }
}

impl From<[u8; 20]> for ElementId {
    fn from(opaque_id: [u8; 20]) -> Self {
        ElementId::OpaqueId(opaque_id)
    }
}

/// A rectangle to be rendered in the window at the given position and size.
/// Passed as an argument [`Window::paint_quad`].
#[derive(Clone)]
pub struct PaintQuad {
    /// The bounds of the quad within the window.
    pub bounds: Bounds<Pixels>,
    /// The radii of the quad's corners.
    pub corner_radii: Corners<Pixels>,
    /// The background color of the quad.
    pub background: Background,
    /// The widths of the quad's borders.
    pub border_widths: Edges<Pixels>,
    /// The color of the quad's borders.
    pub border_color: Hsla,
    /// The style of the quad's borders.
    pub border_style: BorderStyle,
    /// The box to which the background is clipped.
    pub background_clip: crate::BackgroundClip,
}

impl PaintQuad {
    /// Sets the clipping box while preserving background positioning.
    pub fn background_clip(self, background_clip: crate::BackgroundClip) -> Self {
        Self {
            background_clip,
            ..self
        }
    }

    /// Sets the corner radii of the quad.
    pub fn corner_radii(self, corner_radii: impl Into<Corners<Pixels>>) -> Self {
        PaintQuad {
            corner_radii: corner_radii.into(),
            ..self
        }
    }

    /// Sets the border widths of the quad.
    pub fn border_widths(self, border_widths: impl Into<Edges<Pixels>>) -> Self {
        PaintQuad {
            border_widths: border_widths.into(),
            ..self
        }
    }

    /// Sets the border color of the quad.
    pub fn border_color(self, border_color: impl Into<Hsla>) -> Self {
        PaintQuad {
            border_color: border_color.into(),
            ..self
        }
    }

    /// Sets the background color of the quad.
    pub fn background(self, background: impl Into<Background>) -> Self {
        PaintQuad {
            background: background.into(),
            ..self
        }
    }
}

/// Creates a quad with the given parameters.
pub fn quad(
    bounds: Bounds<Pixels>,
    corner_radii: impl Into<Corners<Pixels>>,
    background: impl Into<Background>,
    border_widths: impl Into<Edges<Pixels>>,
    border_color: impl Into<Hsla>,
    border_style: BorderStyle,
) -> PaintQuad {
    PaintQuad {
        bounds,
        corner_radii: corner_radii.into(),
        background: background.into(),
        border_widths: border_widths.into(),
        border_color: border_color.into(),
        border_style,
        background_clip: crate::BackgroundClip::BorderBox,
    }
}

/// Creates a filled quad with the given bounds and background color.
pub fn fill(bounds: impl Into<Bounds<Pixels>>, background: impl Into<Background>) -> PaintQuad {
    PaintQuad {
        bounds: bounds.into(),
        corner_radii: (0.).into(),
        background: background.into(),
        border_widths: (0.).into(),
        border_color: transparent_black(),
        border_style: BorderStyle::default(),
        background_clip: crate::BackgroundClip::BorderBox,
    }
}

/// Creates a rectangle outline with the given bounds, border color, and a 1px border width
pub fn outline(
    bounds: impl Into<Bounds<Pixels>>,
    border_color: impl Into<Hsla>,
    border_style: BorderStyle,
) -> PaintQuad {
    PaintQuad {
        bounds: bounds.into(),
        corner_radii: (0.).into(),
        background: transparent_black().into(),
        border_widths: (1.).into(),
        border_color: border_color.into(),
        border_style,
        background_clip: crate::BackgroundClip::BorderBox,
    }
}

#[inline(never)]
fn with_element_arena_erased(callback: &mut dyn FnMut(&mut Arena)) -> Result<(), AccessError> {
    if let Some(arena_pointer) = CURRENT_ELEMENT_ARENA.try_with(Cell::get)? {
        // SAFETY: The pointer is valid for the duration of the draw operation
        // that set it, and we're being called during that same draw.
        let arena_cell = unsafe { &*arena_pointer };
        callback(&mut arena_cell.borrow_mut());
        Ok(())
    } else {
        ELEMENT_ARENA.try_with(|arena| callback(&mut arena.borrow_mut()))
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::FluentBuilder;
    #[crate::test]
    fn shadow_spread_preserves_rounded_and_sharp_corner_geometry(cx: &mut crate::TestAppContext) {
        struct Probe;
        impl crate::Render for Probe {
            fn render(
                &mut self,
                _: &mut crate::Window,
                _: &mut crate::Context<Self>,
            ) -> impl crate::IntoElement {
                use crate::prelude::*;
                crate::div().children([0., 0.5, 8.].map(|radius| {
                    crate::div()
                        .w(crate::px(100.))
                        .h(crate::px(36.))
                        .rounded(crate::px(radius))
                        .shadow(vec![
                            crate::BoxShadow::new(crate::px(0.), crate::px(0.), crate::black())
                                .spread_radius(crate::px(1.)),
                        ])
                }))
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Probe);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            let shadows = window.painted_shadows();
            assert_eq!(shadows.len(), 3);
            for (shadow, expected) in shadows.iter().zip([0., 1.375, 9.]) {
                assert_eq!(
                    shadow.corner_radii.top_left,
                    crate::px(expected).scale(window.scale_factor())
                );
            }
        });
    }
    #[crate::test]
    fn group_opacity_composites_overlapping_content_before_fading(cx: &mut crate::TestAppContext) {
        struct Probe;
        impl crate::Render for Probe {
            fn render(
                &mut self,
                _: &mut crate::Window,
                _: &mut crate::Context<Self>,
            ) -> impl crate::IntoElement {
                use crate::prelude::*;
                crate::div()
                    .id("group")
                    .size(crate::px(32.))
                    .bg(crate::red())
                    .opacity(0.5)
                    .composite_opacity()
                    .child(crate::div().size(crate::px(16.)).bg(crate::blue()))
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Probe);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            let passes = window
                .rendered_frame
                .scene
                .compositing_passes()
                .expect("isolated opacity group");
            let (content, mask) = passes
                .iter()
                .find_map(|pass| match pass {
                    crate::scene::ScenePass::AlphaMask { content, mask } => Some((content, mask)),
                    _ => None,
                })
                .expect("opacity mask pass");
            assert_eq!(content.quads.len(), 2);
            assert!(
                content
                    .quads
                    .iter()
                    .all(|q| q.background.as_solid().unwrap().a == 1.)
            );
            assert_eq!(mask.quads.len(), 1);
            assert_eq!(mask.quads[0].background.as_solid().unwrap().a, 0.5);
            assert_eq!(window.element_opacity, 1.);
        });
    }

    use std::any::Any;
    use std::{
        cell::{Cell, RefCell},
        path::PathBuf,
        rc::Rc,
        time::Duration,
    };

    use crate::{
        AnyWindowHandle, AppContext as _, BackGestureEvent, BackGesturePhase, Bounds, ContentMask,
        Context, DevicePixels, DispatchPhase, DragMoveEvent, Empty, ExternalDragPayload,
        ExternalPaths, FileDragPaths, FileDropEvent, FocusHandle, InputEvent as _,
        InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, LongPressEvent, MouseButton,
        MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, PlatformInput,
        PlatformSurfaceAttachment, Point, Render, RequestFrameOptions, ScaledPixels,
        StatefulInteractiveElement as _, Styled, TestAppContext, TouchDragEvent, TouchEvent,
        TouchId, TouchPhase, Underline, UnderlineStyle, Window, WindowAppearance, WindowOptions,
        canvas, div, hsla, point, px, size,
    };

    #[gpui::test]
    fn pointer_cursor_survives_boundaries_stationary_redraw_and_cached_deferred_children(
        cx: &mut TestAppContext,
    ) {
        #[derive(Clone, Copy, Debug)]
        enum Placement {
            Direct,
            Cached,
            DeferredCached,
        }
        struct CursorChild {
            renders: Rc<Cell<usize>>,
        }
        impl Render for CursorChild {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                div()
                    .id("pointer-button")
                    .debug_selector(|| "pointer-button".into())
                    .relative()
                    .w(px(120.))
                    .h(px(40.))
                    .cursor_pointer()
                    .composite_opacity()
                    .hover(|style| style.bg(crate::black().opacity(0.1)))
                    .child(div().absolute().inset(px(1.)).rounded(px(8.)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_full()
                            .child(div().translate_y(px(-0.5)).child("Clickable")),
                    )
                    .child(
                        div()
                            .id("hover-observer")
                            .absolute()
                            .inset_0()
                            .on_hover(cx.listener(|_, _, _, cx| cx.notify())),
                    )
            }
        }
        struct CursorHost {
            child: crate::Entity<CursorChild>,
            placement: Placement,
        }
        impl Render for CursorHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let child = match self.placement {
                    Placement::Direct => self.child.clone().into_any_element(),
                    Placement::Cached => self
                        .child
                        .clone()
                        .cached(crate::StyleRefinement::default().w(px(120.)).h(px(40.)))
                        .into_any_element(),
                    Placement::DeferredCached => crate::deferred(
                        self.child
                            .clone()
                            .cached(crate::StyleRefinement::default().w(px(120.)).h(px(40.))),
                    )
                    .into_any_element(),
                };
                div().size_full().child(
                    div()
                        .absolute()
                        .left(px(20.))
                        .top(px(20.))
                        .w(px(120.))
                        .h(px(40.))
                        .child(child),
                )
            }
        }
        for placement in [
            Placement::Direct,
            Placement::Cached,
            Placement::DeferredCached,
        ] {
            let renders = Rc::new(Cell::new(0));
            let (owner, cx) = cx.add_window_view(|_, cx| CursorHost {
                child: cx.new(|_| CursorChild {
                    renders: renders.clone(),
                }),
                placement,
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let bounds = cx
                .debug_bounds("pointer-button")
                .expect("pointer target must be laid out");
            let y = bounds.center().y;
            for (x, expected) in [
                (bounds.left() - px(0.5), None),
                (
                    bounds.left() + px(0.5),
                    Some(crate::CursorStyle::PointingHand),
                ),
                (
                    bounds.left() + px(2.),
                    Some(crate::CursorStyle::PointingHand),
                ),
                (bounds.center().x, Some(crate::CursorStyle::PointingHand)),
                (
                    bounds.right() - px(0.5),
                    Some(crate::CursorStyle::PointingHand),
                ),
                (bounds.right() + px(0.5), None),
            ] {
                cx.simulate_mouse_move(point(x, y), None, crate::Modifiers::default());
                for redraw in 0..3 {
                    if redraw > 0 {
                        owner.update(cx, |_, cx| cx.notify());
                    }
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    cx.update(|window, _| {
                        let requests = window.rendered_frame.cursor_styles.iter().map(|request| (request.hitbox_id, request.style)).collect::<Vec<_>>();
                        assert_eq!(window.rendered_frame.cursor_style(window), expected,
                            "placement={placement:?}, x={x:?}, redraw={redraw}, requests={requests:?}, hovered={:?}, hitboxes={:?}", window.mouse_hit_test.ids, window.rendered_frame.hitboxes);
                    });
                }
            }
            cx.simulate_mouse_move(bounds.center(), None, crate::Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let settled = renders.get();
            owner.update(cx, |_, cx| cx.notify());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            if !matches!(placement, Placement::Direct) {
                assert_eq!(
                    renders.get(),
                    settled,
                    "cached cursor requests must actually be replayed: {placement:?}"
                );
            }
            cx.update(|window, _| {
                assert_eq!(
                    window.rendered_frame.cursor_style(window),
                    Some(crate::CursorStyle::PointingHand)
                )
            });
        }
    }

    #[gpui::test]
    fn none_cursor_replays_cached_deferred_requests_and_releases_capture_and_removed_views(cx: &mut TestAppContext) {
        #[derive(Clone, Copy, Debug)]
        enum Placement { Direct, Cached, Deferred }
        struct Leaf { renders: Rc<Cell<usize>> }
        impl Render for Leaf {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                div().id("none-cursor-leaf").debug_selector(|| "none-cursor-leaf".into())
                    .size_full().cursor(crate::CursorStyle::None)
            }
        }
        struct Host { child: crate::Entity<Leaf>, placement: Placement, mounted: bool, override_style: Option<crate::CursorStyle> }
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let child = self.mounted.then(|| match self.placement {
                    Placement::Direct => self.child.clone().into_any_element(),
                    Placement::Cached => self.child.clone().cached(crate::StyleRefinement::default().w(px(120.)).h(px(40.))).into_any_element(),
                    Placement::Deferred => crate::deferred(self.child.clone().cached(crate::StyleRefinement::default().w(px(120.)).h(px(40.)))).into_any_element(),
                });
                div().size_full()
                    .child(div().absolute().left(px(20.)).top(px(20.)).w(px(120.)).h(px(40.)).children(child))
                    .when_some(self.override_style, |root, style| root.child(canvas(|_, _, _| (), move |_, _, window, _| window.set_window_cursor_style(style)).size(px(1.))))
            }
        }
        for placement in [Placement::Direct, Placement::Cached, Placement::Deferred] {
            let renders = Rc::new(Cell::new(0));
            let (owner, cx) = cx.add_window_view(|_, cx| Host {
                child: cx.new(|_| Leaf { renders: renders.clone() }), placement, mounted: true, override_style: None,
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let bounds = cx.debug_bounds("none-cursor-leaf").expect("none cursor target must be laid out");
            cx.simulate_mouse_move(bounds.center(), None, crate::Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let settled_renders = renders.get();
            owner.update(cx, |_, cx| cx.notify());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, _| assert_eq!(window.rendered_frame.cursor_style(window), Some(crate::CursorStyle::None), "placement={placement:?}"));
            if !matches!(placement, Placement::Direct) { assert_eq!(renders.get(), settled_renders, "cached replay must avoid rendering the child"); }
            cx.update(|window, _| {
                let id = window.rendered_frame.cursor_styles.iter().find(|request| request.style == crate::CursorStyle::None).and_then(|request| request.hitbox_id).expect("cursor request must own a hitbox");
                window.capture_pointer(id);
            });
            let outside = point(bounds.right() + px(20.), bounds.center().y);
            cx.simulate_mouse_move(outside, Some(crate::MouseButton::Left), crate::Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, _| assert_eq!(window.rendered_frame.cursor_style(window), Some(crate::CursorStyle::None), "capture retains the cursor outside its bounds"));
            cx.update(|window, _| window.release_pointer());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, _| assert_eq!(window.rendered_frame.cursor_style(window), None, "release restores the cursor of the actual hit target"));
            cx.simulate_mouse_move(bounds.center(), None, crate::Modifiers::default());
            owner.update(cx, |owner, cx| { owner.override_style = Some(crate::CursorStyle::Arrow); cx.notify(); });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, _| assert_eq!(window.rendered_frame.cursor_style(window), Some(crate::CursorStyle::Arrow), "a window cursor override wins over a hidden child"));
            owner.update(cx, |owner, cx| { owner.override_style = None; owner.mounted = false; cx.notify(); });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|window, _| assert_eq!(window.rendered_frame.cursor_style(window), None, "removing the cursor owner must remove its request"));
        }
    }

    #[gpui::test]
    fn deferred_choices_keep_their_actual_focused_ax_parent(cx: &mut TestAppContext) {
        struct Choice {
            renders: Rc<Cell<usize>>,
            nested: bool,
        }
        impl Render for Choice {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let choice = div()
                    .id("choice")
                    .role(crate::Role::ListBoxOption)
                    .aria_label("Choice")
                    .aria_active_descendant()
                    .child("Choice");
                let choice = if self.nested {
                    crate::deferred(choice).into_any_element()
                } else {
                    choice.into_any_element()
                };
                div().id("choices").role(crate::Role::ListBox).child(choice)
            }
        }
        struct Owner {
            focus: FocusHandle,
            child: crate::Entity<Choice>,
            deferred: bool,
            visible: bool,
        }
        impl Render for Owner {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut input = div()
                    .id("owner")
                    .role(crate::Role::ComboBox)
                    .track_focus(&self.focus);
                if self.visible {
                    let child = self.child.clone().cached(crate::StyleRefinement::default());
                    let child = if self.deferred {
                        crate::deferred(child).into_any_element()
                    } else {
                        child.into_any_element()
                    };
                    input = input.child(child);
                }
                input
            }
        }
        for (deferred, nested) in [(false, false), (true, false), (true, true)] {
            let renders = Rc::new(Cell::new(0));
            let window = cx.add_window({
                let renders = renders.clone();
                move |_, cx| Owner {
                    focus: cx.focus_handle(),
                    child: cx.new(|_| Choice { renders, nested }),
                    deferred,
                    visible: true,
                }
            });
            window
                .update(cx, |view, window, cx| {
                    window.activate_window();
                    view.focus.focus(window, cx);
                })
                .unwrap();
            cx.executor().run_until_parked();
            cx.update_window(window.into(), |_, window, _| {
                window.simulate_a11y_activation().unwrap();
            })
            .unwrap();
            cx.executor().run_until_parked();
            let inspect = |window: &Window| {
                let tree: serde_json::Value =
                    serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                let nodes = tree["nodes"].as_object().unwrap();
                let owner = tree["gpui_focus"].as_str().expect("real focused owner");
                let list = nodes
                    .iter()
                    .find(|(_, node)| node["aria"]["role"] == "ListBox")
                    .unwrap()
                    .0;
                assert!(
                    nodes[owner]["children"]
                        .as_array()
                        .is_some_and(|children| children
                            .iter()
                            .any(|id| id.as_str() == Some(list.as_str()))),
                    "deferred={deferred}: list must be an actual owner child: {tree}"
                );
                let active = tree["active_descendant_focus"]
                    .as_str()
                    .expect("focused ancestor owns its highlighted descendant");
                assert_eq!(nodes[active]["aria"]["label"], "Choice");
            };
            cx.update_window(window.into(), |_, window, cx| {
                window.draw(cx).clear(cx);
                inspect(window);
            })
            .unwrap();
            let first = renders.get();
            cx.update_window(window.into(), |_, window, cx| {
                window.draw(cx).clear(cx);
                inspect(window);
            })
            .unwrap();
            assert_eq!(
                renders.get(),
                first,
                "AX replay must retain actual cached reuse"
            );
            cx.update_window(window.into(), |_, window, cx| {
                window.with_inert_content(|window| window.draw(cx).clear(cx));
                let tree: serde_json::Value =
                    serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                assert!(tree["active_descendant_focus"].is_null());
                assert!(
                    !tree["nodes"]
                        .as_object()
                        .unwrap()
                        .values()
                        .any(|node| node["aria"]["label"] == "Choice")
                );
            })
            .unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                window.draw(cx).clear(cx);
                inspect(window);
            })
            .unwrap();
            window
                .update(cx, |view, _, cx| {
                    view.visible = false;
                    cx.notify();
                })
                .unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                window.draw(cx).clear(cx);
                let tree: serde_json::Value =
                    serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                assert!(tree["active_descendant_focus"].is_null());
                assert!(
                    !tree["nodes"]
                        .as_object()
                        .unwrap()
                        .values()
                        .any(|node| node["aria"]["label"] == "Choice")
                );
            })
            .unwrap();
        }
    }

    #[gpui::test]
    fn unmounted_focus_restoration_does_not_request_a_redundant_frame(cx: &mut TestAppContext) {
        struct Probe {
            first: FocusHandle,
            fallback: FocusHandle,
            visible: bool,
            _subscription: crate::Subscription,
        }
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let element = div();
                if self.visible {
                    element.child(div().id("first").track_focus(&self.first).child("First"))
                } else {
                    element
                }
            }
        }
        let (view, cx) = cx.add_window_view(|w, cx| Probe {
            first: cx.focus_handle(),
            fallback: cx.focus_handle(),
            visible: true,
            _subscription: cx.on_focus_lost(w, |v: &mut Probe, w, cx| v.fallback.focus(w, cx)),
        });
        cx.update(|w, cx| {
            w.activate_window();
            let first = view.read(cx).first.clone();
            first.focus(w, cx);
            w.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.visible = false;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(
                !w.invalidator.is_dirty(),
                "Restoring an unmounted handle must preserve the existing focus-lost redraw guard"
            );
        });
    }
    #[gpui::test]
    fn refresh_requested_by_focus_listener_schedules_another_frame(cx: &mut TestAppContext) {
        struct Probe {
            first: FocusHandle,
            second: FocusHandle,
        }
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(div().id("first").track_focus(&self.first).child("First"))
                    .child(div().id("second").track_focus(&self.second).child("Second"))
            }
        }
        let (view, cx) = cx.add_window_view(|_, cx| Probe {
            first: cx.focus_handle(),
            second: cx.focus_handle(),
        });
        let first = cx.update(|_, cx| view.read(cx).first.clone());
        let _subscription = cx.update(|w, cx| w.on_focus_out(&first, cx, |_, w, _| w.refresh()));
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.activate_window();
            first.focus(w, cx);
            w.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let second = view.read(cx).second.clone();
            second.focus(w, cx);
            w.draw(cx).clear(cx);
            assert!(
                w.invalidator.is_dirty(),
                "A focus listener's explicit refresh must survive the focus phase"
            );
            assert!(w.refreshing, "The next frame must redraw cached views too");
            w.draw(cx).clear(cx);
            assert!(
                !w.invalidator.is_dirty(),
                "No focus change must mean no additional frame demand"
            );
        });
    }
    #[gpui::test]
    async fn test_focus_handle_release(cx: &mut TestAppContext) {
        let (handle, survivor) = cx.update(|cx| (cx.focus_handle(), cx.focus_handle()));
        let handle_id = handle.id;
        let weak_handle = handle.downgrade();
        let retained = handle.clone();
        drop(handle);

        cx.update(|_| {});
        cx.read(|cx| {
            let handles = cx.focus_handles.read();
            assert_eq!(handles.handles.len(), 2);
            assert!(handles.dropped_handles.is_empty());
        });
        assert_eq!(weak_handle.upgrade().as_ref(), Some(&retained));

        cx.background_spawn(async move { drop(retained) }).await;
        assert_eq!(weak_handle.upgrade(), None);
        cx.read(|cx| {
            assert_eq!(cx.focus_handles.read().dropped_handles, [handle_id]);
        });
        cx.update(|_| {});
        cx.read(|cx| {
            let handles = cx.focus_handles.read();
            assert_eq!(handles.handles.keys().collect::<Vec<_>>(), [survivor.id]);
            assert!(handles.dropped_handles.is_empty());
        });

        let replacements = cx.update(|cx| [cx.focus_handle(), cx.focus_handle()]);
        assert_eq!(weak_handle.upgrade(), None);
        cx.update(|cx| {
            drop(replacements);
            cx.defer(move |_| drop(survivor));
        });
        cx.read(|cx| {
            let handles = cx.focus_handles.read();
            assert_eq!(handles.handles.len(), 0);
            assert!(handles.dropped_handles.is_empty());
        });
    }

    #[gpui::test]
    fn test_dropped_focus_handle_blurs_only_its_windows(cx: &mut TestAppContext) {
        let windows = [
            cx.add_window(|_, _| EmptyView),
            cx.add_window(|_, _| EmptyView),
            cx.add_window(|_, _| EmptyView),
            cx.add_window(|_, _| EmptyView),
            cx.add_window(|_, _| EmptyView),
        ];
        let (handle, other_handle, survivor) =
            cx.update(|cx| (cx.focus_handle(), cx.focus_handle(), cx.focus_handle()));
        for window in &windows[..2] {
            window
                .update(cx, |_, window, cx| window.focus(&handle, cx))
                .expect("window exists");
        }
        windows[2]
            .update(cx, |_, window, cx| window.focus(&other_handle, cx))
            .expect("window exists");
        windows[3]
            .update(cx, |_, window, cx| window.focus(&survivor, cx))
            .expect("window exists");

        cx.update(|cx| {
            for _ in 0..1_000 {
                drop(cx.focus_handle());
            }
            drop((handle, other_handle));
        });
        for window in &windows[..3] {
            window
                .update(cx, |_, window, _| assert_eq!(window.focus, None))
                .expect("window exists");
        }
        windows[3]
            .update(cx, |_, window, cx| {
                assert_eq!(window.focused(cx).as_ref(), Some(&survivor));
                assert_eq!(window.focus_generation, 1);
            })
            .expect("window exists");
        windows[4]
            .update(cx, |_, window, _| {
                assert_eq!(window.focus, None);
                assert_eq!(window.focus_generation, 0);
            })
            .expect("window exists");
    }

    #[cfg(feature = "profiler")]
    #[gpui::test]
    fn test_frame_requests_and_skips_are_journaled(cx: &mut TestAppContext) {
        use crate::FrameRequestSource;
        use crate::profiler::journal::{
            self, ForegroundJournalEntry, FrameSkipReason, IntervalBoundary,
        };
        use scheduler::Instant;

        cx.app.borrow_mut().mode = crate::app::GpuiMode::Production;
        let window = cx.add_window(|_, _| EmptyView);
        let platform_window = cx.test_window(window.into());
        platform_window.simulate_frame_request(RequestFrameOptions::default());
        let (journal, _guard) = journal::install_test_foreground_journal(64, 4);
        let mut collector = journal.collector();

        for (signal_at, source) in [
            (Some(Instant::now()), FrameRequestSource::NativeCallback),
            (Some(Instant::now()), FrameRequestSource::LocalSchedule),
            (None, FrameRequestSource::NativeCallback),
        ] {
            platform_window.simulate_frame_request(RequestFrameOptions {
                signal_at,
                signal_source: source,
                require_presentation: true,
                ..Default::default()
            });
            let entries = collector.collect_unseen().entries;
            let signal_index = entries
                .iter()
                .position(|entry| {
                    matches!(
                        entry,
                        ForegroundJournalEntry::PlatformSignal(signal)
                            if signal.window_id == window.window_id()
                                && signal.signal_at == signal_at
                                && signal.source == source
                                && signal_at.is_none_or(|at| signal.handled_at >= at)
                    )
                })
                .expect("frame request metadata");
            let skip_index = entries
                .iter()
                .position(|entry| {
                    matches!(
                        entry,
                        ForegroundJournalEntry::Boundary(IntervalBoundary::FrameSkipped(skipped))
                            if skipped.window_id == window.window_id()
                                && skipped.reason == FrameSkipReason::NoRenderNeeded
                    )
                })
                .expect("completed no-render boundary");
            assert!(signal_index < skip_index);
        }
    }

    #[cfg(feature = "profiler")]
    #[gpui::test]
    fn test_frame_demand_survives_throttling(cx: &mut TestAppContext) {
        use crate::profiler::journal::{
            self, ForegroundJournalEntry, FrameSkipReason, IntervalBoundary,
        };
        use scheduler::Instant;

        // Test mode draws during effect flushing, bypassing platform frame throttling.
        cx.app.borrow_mut().mode = crate::app::GpuiMode::Production;
        let (journal, _guard) = journal::install_test_foreground_journal(256, 4);
        let mut collector = journal.collector();
        for initially_dirty in [true, false] {
            // Keep the throttle closed without depending on short wall-clock deadlines.
            let window = cx
                .app
                .borrow_mut()
                .open_window(
                    WindowOptions {
                        inactive_frame_interval: Some(Duration::from_secs(3600)),
                        ..Default::default()
                    },
                    |_, cx| cx.new(|_| EmptyView),
                )
                .expect("open inactive test window");
            let platform_window = cx.test_window(window.into());
            platform_window.simulate_active_status_change(false);
            platform_window.simulate_frame_request(RequestFrameOptions::default());
            let callback_ran = Rc::new(Cell::new(false));
            let draws_before = window
                .update(cx, |_, window, _| {
                    let draws_before = window
                        .frame_duration_snapshot()
                        .draw_duration_histogram
                        .len();
                    if initially_dirty {
                        window.refresh();
                    }
                    window.on_next_frame({
                        let callback_ran = callback_ran.clone();
                        move |window, _| {
                            callback_ran.set(true);
                            window.refresh();
                        }
                    });
                    draws_before
                })
                .expect("schedule throttled frame");
            // Skips only seal retained work, so give the throttled skip some.
            let input_at = Instant::now();
            journal::record_input(journal::InputTiming {
                kind: "test",
                start: input_at,
                end: input_at,
                caused_invalidation: false,
            });
            collector.collect_unseen();
            platform_window.simulate_frame_request(RequestFrameOptions {
                signal_at: Some(Instant::now()),
                ..Default::default()
            });
            window
                .update(cx, |_, window, _| {
                    assert_eq!(
                        window
                            .frame_duration_snapshot()
                            .draw_duration_histogram
                            .len(),
                        draws_before,
                    );
                })
                .expect("inspect deferred frame");
            assert!(!callback_ran.get());
            assert!(collector.collect_unseen().entries.iter().any(|entry| {
                matches!(
                    entry,
                    ForegroundJournalEntry::Boundary(IntervalBoundary::FrameSkipped(skipped))
                        if skipped.window_id == window.window_id()
                            && skipped.reason == FrameSkipReason::InactiveFrameRateLimit
                )
            }));
            platform_window.simulate_frame_request(RequestFrameOptions {
                signal_at: Some(Instant::now()),
                require_presentation: true,
                ..Default::default()
            });
            window
                .update(cx, |_, window, _| {
                    assert_eq!(
                        window
                            .frame_duration_snapshot()
                            .draw_duration_histogram
                            .len(),
                        draws_before + 1,
                    );
                })
                .expect("inspect presented frame");
            assert!(callback_ran.get());
        }
    }

    use super::ManagedPlatformSurface;

    struct TestPlatformSurface {
        bounds: Cell<Bounds<DevicePixels>>,
        parent_origin: Cell<Point<DevicePixels>>,
    }

    impl PlatformSurfaceAttachment for TestPlatformSurface {
        fn set_bounds(&self, bounds: Bounds<DevicePixels>) -> anyhow::Result<()> {
            self.bounds.set(bounds);
            Ok(())
        }

        fn bounds(&self) -> Bounds<DevicePixels> {
            self.bounds.get()
        }

        fn set_parent_origin(&self, origin: Point<DevicePixels>) -> anyhow::Result<()> {
            self.parent_origin.set(origin);
            Ok(())
        }

        fn set_visible(&self, _visible: bool) -> anyhow::Result<()> {
            Ok(())
        }

        fn platform_handle(&self) -> anyhow::Result<Box<dyn Any>> {
            Ok(Box::new(()))
        }
    }

    #[test]
    fn managed_composition_surface_tracks_window_geometry_changes() {
        let platform_surface = Rc::new(TestPlatformSurface {
            bounds: Cell::new(Bounds::default()),
            parent_origin: Cell::new(Point::default()),
        });
        let geometry_dirty = Rc::new(Cell::new(false));
        let surface = ManagedPlatformSurface {
            platform_surface: platform_surface.clone(),
            bounds: Cell::new(Bounds::default()),
            geometry_dirty: geometry_dirty.clone(),
        };
        let bounds = Bounds {
            origin: Point {
                x: DevicePixels(25),
                y: DevicePixels(40),
            },
            size: size(DevicePixels(300), DevicePixels(200)),
        };
        let parent_origin = Point {
            x: DevicePixels(10),
            y: DevicePixels(15),
        };

        assert!(surface.set_bounds(bounds).is_ok());
        assert!(surface.set_parent_origin(parent_origin).is_ok());

        assert_eq!(surface.bounds(), bounds);
        assert_eq!(platform_surface.bounds.get(), bounds);
        assert_eq!(platform_surface.parent_origin.get(), parent_origin);
        assert!(geometry_dirty.get());
    }

    /// Visibility transitions reach observers exactly once each, with the new
    /// state already stored on the window, and never wake the platform for a
    /// frame: the platform requests one itself when it resumes presenting.
    #[gpui::test]
    fn test_window_visibility(cx: &mut TestAppContext) {
        use crate::WindowVisibility;

        let window = cx.add_window(|_, _| EmptyView);
        let observed = Rc::new(RefCell::new(Vec::new()));
        let _subscription = window
            .update(cx, {
                let observed = observed.clone();
                move |_, window, _| {
                    assert_eq!(window.visibility(), WindowVisibility::Visible);
                    assert!(window.is_visible());
                    window.observe_window_visibility(move |visibility, window, _| {
                        assert_eq!(window.visibility(), visibility);
                        observed.borrow_mut().push(visibility);
                    })
                }
            })
            .unwrap();
        let test_window = cx.test_window(window.into());
        let frame_wake_count = test_window.frame_wake_count();

        test_window.simulate_visibility_change(WindowVisibility::Hidden);
        assert_eq!(*observed.borrow(), [WindowVisibility::Hidden]);
        window
            .update(cx, |_, window, _| assert!(!window.is_visible()))
            .unwrap();

        // Platforms may report the same state again; observers only see changes.
        test_window.simulate_visibility_change(WindowVisibility::Hidden);
        assert_eq!(observed.borrow().len(), 1);

        test_window.simulate_visibility_change(WindowVisibility::Visible);
        assert_eq!(
            *observed.borrow(),
            [WindowVisibility::Hidden, WindowVisibility::Visible]
        );
        window
            .update(cx, |_, window, _| assert!(window.is_visible()))
            .unwrap();
        assert_eq!(test_window.frame_wake_count(), frame_wake_count);
    }

    /// App learns display state from the platform's display notifications,
    /// and a window from the platform's report of which display it is on.
    #[gpui::test]
    fn test_display_tracking(cx: &mut TestAppContext) {
        use crate::{DisplayChanges, DisplayEvent, DisplayId, Subscription};

        let sixty_hertz = Duration::from_secs(1) / 60;
        let one_hundred_twenty_hertz = Duration::from_secs(1) / 120;
        let one_hundred_forty_four_hertz = Duration::from_secs(1) / 144;

        let display_events = Rc::new(RefCell::new(Vec::new()));
        let _display_subscription = cx.update({
            let display_events = display_events.clone();
            move |cx| cx.observe_displays(move |event, _| display_events.borrow_mut().push(event))
        });

        let window = cx.add_window(|window, cx| DisplayTracker {
            refresh_intervals: Vec::new(),
            _subscription: cx.observe_window_display(
                window,
                |tracker: &mut DisplayTracker, window, cx| {
                    tracker.refresh_intervals.push(window.refresh_interval(cx));
                },
            ),
        });
        let window_notifications = Rc::new(RefCell::new(Vec::new()));
        let _window_subscription = window
            .update(cx, {
                let window_notifications = window_notifications.clone();
                move |_, window, cx| {
                    assert_eq!(window.refresh_interval(cx), Some(sixty_hertz));
                    window.observe_window_display(move |window, cx| {
                        window_notifications
                            .borrow_mut()
                            .push((window.display_id, window.refresh_interval(cx)));
                    })
                }
            })
            .unwrap();
        let test_window = cx.test_window(window.into());

        // The window may hear that it moved before App hears the display was
        // connected. App learns about the display before the window's
        // observers run, and the platform's later notification changes
        // nothing.
        cx.test_platform()
            .connect_display(DisplayId(2), Some(one_hundred_twenty_hertz));
        test_window.simulate_move_to_display(DisplayId(2));
        assert_eq!(
            window_notifications.take(),
            [(Some(DisplayId(2)), Some(one_hundred_twenty_hertz))]
        );
        assert_eq!(display_events.take(), [DisplayEvent::Added(DisplayId(2))]);
        cx.simulate_display_refresh_interval_change(DisplayId(2), Some(one_hundred_twenty_hertz));
        assert!(window_notifications.borrow().is_empty());

        // Platforms may report a move that isn't one.
        test_window.simulate_move_to_display(DisplayId(2));
        assert!(window_notifications.borrow().is_empty());

        cx.simulate_display_refresh_interval_change(
            DisplayId(2),
            Some(one_hundred_forty_four_hertz),
        );
        assert_eq!(
            window_notifications.take(),
            [(Some(DisplayId(2)), Some(one_hundred_forty_four_hertz))]
        );

        // Changes to a display the window isn't on don't notify it.
        cx.simulate_display_refresh_interval_change(DisplayId(1), Some(one_hundred_twenty_hertz));
        cx.simulate_display_removed(DisplayId(1));
        assert!(window_notifications.borrow().is_empty());

        assert_eq!(
            display_events.take(),
            [
                DisplayEvent::Changed {
                    id: DisplayId(2),
                    changes: DisplayChanges::REFRESH_INTERVAL,
                },
                DisplayEvent::Changed {
                    id: DisplayId(1),
                    changes: DisplayChanges::REFRESH_INTERVAL,
                },
                DisplayEvent::Removed(DisplayId(1)),
            ]
        );
        window
            .update(cx, |tracker, _, _| {
                assert_eq!(
                    tracker.refresh_intervals,
                    [
                        Some(one_hundred_twenty_hertz),
                        Some(one_hundred_forty_four_hertz)
                    ]
                );
            })
            .unwrap();

        struct DisplayTracker {
            refresh_intervals: Vec<Option<Duration>>,
            _subscription: Subscription,
        }

        impl Render for DisplayTracker {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                Empty
            }
        }
    }

    #[gpui::test]
    fn test_fully_visible_bounds_preserve_layout_viewport(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let mut platform_window = cx.test_window(window.into());
        platform_window.simulate_resize(size(px(400.), px(800.)));
        window
            .update(cx, |_, window, _| {
                assert_eq!(
                    window.visual_viewport_bounds(),
                    Bounds::new(Point::default(), size(px(400.), px(800.)))
                );
                assert_eq!(
                    window.fully_visible_bounds(),
                    window.visual_viewport_bounds()
                );
            })
            .unwrap();

        platform_window.simulate_frame_request(RequestFrameOptions::default());
        let wakes = platform_window.frame_wake_count();
        let visual_bounds = Bounds::new(point(px(10.), px(40.)), size(px(380.), px(460.)));
        platform_window.simulate_visual_viewport_change(visual_bounds);
        assert!(platform_window.frame_wake_count() > wakes);
        platform_window.simulate_frame_request(RequestFrameOptions::default());
        let wakes = platform_window.frame_wake_count();
        let insets = crate::WindowInsets {
            safe_area: crate::Edges {
                top: px(60.),
                right: px(20.),
                bottom: px(30.),
                left: px(-10.),
            },
            ime: crate::Edges {
                bottom: px(350.),
                ..Default::default()
            },
            ..Default::default()
        };
        platform_window.simulate_insets_change(insets.clone());
        assert!(platform_window.frame_wake_count() > wakes);
        window
            .update(cx, |_, window, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                assert_eq!(window.insets(), insets);
                assert_eq!(window.viewport_size(), size(px(400.), px(800.)));
                assert_eq!(window.visual_viewport_bounds(), visual_bounds);
                assert_eq!(
                    window.fully_visible_bounds(),
                    Bounds::new(point(px(10.), px(60.)), size(px(370.), px(390.)))
                );
                window.request_virtual_keyboard();
                window.dismiss_virtual_keyboard();
                assert!(focus.is_focused(window));
                assert_eq!(window.viewport_size(), size(px(400.), px(800.)));
            })
            .unwrap();
        assert_eq!(platform_window.virtual_keyboard_requests(), 1);
        assert_eq!(platform_window.virtual_keyboard_dismissals(), 1);

        platform_window.simulate_insets_change(crate::WindowInsets {
            safe_area: crate::Edges {
                top: px(900.),
                left: px(500.),
                ..Default::default()
            },
            ..Default::default()
        });
        window
            .update(cx, |_, window, _| {
                assert_eq!(
                    window.fully_visible_bounds().size,
                    size(Pixels::ZERO, Pixels::ZERO)
                );
            })
            .unwrap();

        // Some backends update geometry snapshots without delivering inset callbacks.
        use crate::PlatformWindow as _;
        platform_window.on_insets_changed(Box::new(|_| {}));
        platform_window.simulate_insets_change(crate::WindowInsets::default());
        window
            .update(cx, |_, window, _| {
                assert_eq!(window.insets(), crate::WindowInsets::default());
            })
            .unwrap();
    }

    struct EmptyView;

    impl Render for EmptyView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    struct OpensWindowOnPaint {
        opened: Rc<Cell<bool>>,
    }

    impl Render for OpensWindowOnPaint {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let opened = self.opened.clone();
            div()
                .size_full()
                .child(canvas(
                    |_, _, _| {},
                    move |_, _, _window, cx| {
                        if !opened.replace(true) {
                            cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| EmptyView))
                                .unwrap();
                        }
                    },
                ))
                // Siblings painted after the canvas: their elements were
                // allocated in the arena before the nested draw, so they detect
                // a mid-draw arena clear when painted afterwards.
                .child(div().child("after"))
        }
    }

    /// Opening a window synchronously draws it and requests an element arena
    /// clear. When that happens from within another window's draw (here: from
    /// an element's paint), the clear must be deferred until the outer draw
    /// finishes, or the outer draw's arena-allocated elements would be freed
    /// out from under it.
    #[test]
    fn test_window_opened_during_draw_defers_arena_clear() {
        let mut cx = TestAppContext::single();

        let opened = Rc::new(Cell::new(false));
        // add_window draws once, which runs the nested open_window mid-draw.
        let window = cx.add_window({
            let opened = opened.clone();
            move |_, _| OpensWindowOnPaint { opened }
        });

        assert!(opened.get());
        assert_eq!(cx.windows().len(), 2);

        // The deferred clear must actually run once the outer draw unwinds:
        // subsequent draws of both windows work against a fresh arena.
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
    }

    #[test]
    fn test_scale_factor_change_preserves_bounds_and_survives_resize() {
        let mut cx = TestAppContext::single();
        let window = cx.add_window(|_, _| EmptyView);
        let handle: AnyWindowHandle = window.into();
        let window_state = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, _| {
                (
                    window.scale_factor(),
                    window.bounds(),
                    window.viewport_size(),
                )
            })
            .unwrap()
        };

        let (scale_factor, mut expected_bounds, _) = window_state(&mut cx);
        assert_eq!(scale_factor, 2.0);

        for (scale_factor, resized_size) in [
            (1.0, size(px(800.), px(600.))),
            (1.25, size(px(640.), px(480.))),
            (2.0, size(px(1024.), px(768.))),
        ] {
            cx.simulate_window_scale_factor_change(handle, scale_factor);
            assert_eq!(
                window_state(&mut cx),
                (scale_factor, expected_bounds, expected_bounds.size)
            );

            cx.simulate_window_resize(handle, resized_size);
            expected_bounds.size = resized_size;
            assert_eq!(
                window_state(&mut cx),
                (scale_factor, expected_bounds, resized_size)
            );
        }
    }

    /// Platforms that stop requesting frames for idle windows (currently web)
    /// rely on the frame waker firing whenever frame demand arises; a demand
    /// source that skips the waker shows up there as a window that silently
    /// stops repainting until unrelated activity wakes it.
    #[gpui::test]
    fn test_frame_waker_fires_on_frame_demand(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let test_window = cx.test_window(window.into());

        // Windows start dirty, and that can predate waker installation;
        // installing the waker must deliver the pending wake or the first
        // frame would never be requested.
        assert!(
            test_window.frame_wake_count() >= 1,
            "opening a window must wake the frame source for the initial frame"
        );

        // Serve outstanding demand (present the frame drawn by `add_window`).
        test_window.simulate_frame_request(RequestFrameOptions::default());

        // An idle window must not wake on clean frames or plain updates, or
        // the frame source could never stop.
        let baseline = test_window.frame_wake_count();
        test_window.simulate_frame_request(RequestFrameOptions::default());
        window.update(cx, |_, _, _| {}).unwrap();
        assert_eq!(
            test_window.frame_wake_count(),
            baseline,
            "clean frames and non-notifying updates must not wake the frame source"
        );

        // Notifying a view in an idle window is the core demand signal.
        window.update(cx, |_, _, cx| cx.notify()).unwrap();
        assert!(
            test_window.frame_wake_count() > baseline,
            "notifying a view in an idle window must wake the frame source"
        );

        // Serving that demand returns to idle without further wakes.
        test_window.simulate_frame_request(RequestFrameOptions::default());
        let baseline = test_window.frame_wake_count();
        test_window.simulate_frame_request(RequestFrameOptions::default());
        assert_eq!(
            test_window.frame_wake_count(),
            baseline,
            "serving demand must return the window to idle"
        );

        // Next-frame callbacks create demand without dirtying the window.
        window
            .update(cx, |_, window, _| window.on_next_frame(|_, _| {}))
            .unwrap();
        assert!(
            test_window.frame_wake_count() > baseline,
            "scheduling a next-frame callback in an idle window must wake the frame source"
        );
    }

    /// A frame request that arrives while next-frame callbacks are pending
    /// must never strand them: either the frame runs them, or (when the
    /// inactive-window frame-rate throttle defers the frame) the waker fires
    /// so another request is delivered.
    #[gpui::test]
    fn test_pending_next_frame_callbacks_are_not_stranded(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let test_window = cx.test_window(window.into());
        // Establish a recent last-frame time so the inactive-window throttle
        // can engage on the next request.
        test_window.simulate_frame_request(RequestFrameOptions::default());

        let callback_ran = Rc::new(Cell::new(false));
        window
            .update(cx, {
                let callback_ran = callback_ran.clone();
                move |_, window, _| {
                    window.on_next_frame(move |_, _| callback_ran.set(true));
                }
            })
            .unwrap();

        let baseline = test_window.frame_wake_count();
        test_window.simulate_frame_request(RequestFrameOptions::default());
        // The test window is inactive, so this request throttles to ~30fps
        // when it lands within the throttle interval of the previous frame
        // (the common case here, but timing-dependent): the callback is
        // deferred and the waker must re-arm the frame source. On a slow run
        // the request instead lands outside the interval and runs the
        // callback directly.
        assert!(
            test_window.frame_wake_count() > baseline || callback_ran.get(),
            "a frame request with pending next-frame callbacks must either run them or re-arm the frame source"
        );
    }

    #[gpui::test]
    fn test_window_reports_no_raw_handle_instead_of_panicking(cx: &mut TestAppContext) {
        use raw_window_handle::{HandleError, HasDisplayHandle as _, HasWindowHandle as _};

        let window = cx.add_window(|_, _| EmptyView);
        window
            .update(cx, |_, window, _| {
                assert!(matches!(
                    window.window_handle(),
                    Err(HandleError::NotSupported)
                ));
                assert!(matches!(
                    window.display_handle(),
                    Err(HandleError::NotSupported)
                ));
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_appearance_change_runs_after_app_update(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let observed_appearance = Rc::new(Cell::new(None));
        let _subscription = window
            .update(cx, {
                let observed_appearance = observed_appearance.clone();
                move |_, window, _| {
                    window.observe_window_appearance(move |window, _| {
                        observed_appearance.set(Some(window.appearance()));
                    })
                }
            })
            .unwrap();
        let test_window = cx.test_window(window.into());

        cx.update(|_| {
            test_window.simulate_appearance_change(WindowAppearance::Dark);
            assert_eq!(observed_appearance.get(), None);
        });
        cx.run_until_parked();

        assert_eq!(observed_appearance.get(), Some(WindowAppearance::Dark));
    }

    #[gpui::test]
    fn queued_frame_callback_wakes_a_parked_render_loop(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| Empty);
        let test_window = cx.test_window(window.into());

        assert!(test_window.simulate_scheduled_frame());
        assert!(test_window.simulate_scheduled_frame());
        assert!(!test_window.frame_scheduled());

        cx.update_window(window.into(), |_, window, _| {
            window.active.set(true);
            window.on_next_frame(|_, _| {});
        })
        .unwrap();
        assert!(
            test_window.frame_scheduled(),
            "queuing work on a parked window must wake the render loop"
        );

        assert!(test_window.simulate_scheduled_frame());
        assert!(
            test_window.frame_scheduled(),
            "presenting the frame must await one compositor callback"
        );
        assert!(test_window.simulate_scheduled_frame());
        assert!(!test_window.frame_scheduled());
    }

    #[gpui::test]
    fn pending_presentation_wakes_a_parked_render_loop(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| Empty);
        let test_window = cx.test_window(window.into());

        assert!(test_window.simulate_scheduled_frame());
        assert!(test_window.simulate_scheduled_frame());
        assert!(!test_window.frame_scheduled());

        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();

        assert!(
            test_window.frame_scheduled(),
            "a rendered scene awaiting presentation must wake the render loop"
        );
    }

    #[gpui::test]
    fn callback_queued_during_a_frame_requests_a_follow_up(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| Empty);
        let test_window = cx.test_window(window.into());

        let callback_ran = Rc::new(Cell::new(false));
        cx.update_window(window.into(), |_, window, _| {
            // Inactive windows are frame-rate throttled, which would defer the
            // ticks this test drives manually.
            window.active.set(true);
            let callback_ran = callback_ran.clone();
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |_, _| callback_ran.set(true));
            });
        })
        .unwrap();

        assert!(test_window.simulate_scheduled_frame());
        assert!(!callback_ran.get());
        assert!(
            test_window.frame_scheduled(),
            "a callback queued mid-frame must schedule a follow-up before the loop parks"
        );

        assert!(test_window.simulate_scheduled_frame());
        assert!(callback_ran.get());
    }

    struct RootView {
        explicit_size: bool,
        child_bounds: Rc<Cell<Bounds<Pixels>>>,
    }

    impl Render for RootView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let child_bounds = self.child_bounds.clone();
            let root = div().flex().flex_col().child(
                canvas(
                    move |bounds, _, _| child_bounds.set(bounds),
                    |_, _, _, _| {},
                )
                .size_full(),
            );
            if self.explicit_size {
                root.w(px(300.)).h(px(200.))
            } else {
                root
            }
        }
    }

    #[test]
    fn auto_sized_window_root_fills_the_window() {
        let mut cx = TestAppContext::single();
        let child_bounds = Rc::new(Cell::new(Bounds::default()));
        let window = cx.add_window({
            let child_bounds = child_bounds.clone();
            move |_, _| RootView {
                explicit_size: false,
                child_bounds,
            }
        });

        let viewport_size = cx
            .update_window(window.into(), |_, window, cx| {
                window.draw(cx).clear(cx);
                window.viewport_size()
            })
            .unwrap();

        assert_eq!(child_bounds.get().size, viewport_size);
    }

    #[test]
    fn explicitly_sized_window_root_keeps_its_size() {
        let mut cx = TestAppContext::single();
        let child_bounds = Rc::new(Cell::new(Bounds::default()));
        let window = cx.add_window({
            let child_bounds = child_bounds.clone();
            move |_, _| RootView {
                explicit_size: true,
                child_bounds,
            }
        });

        cx.update_window(window.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();

        assert_eq!(child_bounds.get().size, size(px(300.), px(200.)));
    }

    struct FileDragView {
        path: PathBuf,
        observed_drag_moves: Rc<RefCell<Vec<Point<Pixels>>>>,
        observed_drops: Rc<RefCell<Vec<PathBuf>>>,
    }

    struct FileDropExitView(Rc<Cell<usize>>);

    impl Render for FileDropExitView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().on_file_drop_exit({
                let observed_file_drop_exit = self.0.clone();
                move |_, _, _| observed_file_drop_exit.set(observed_file_drop_exit.get() + 1)
            })
        }
    }

    impl Render for FileDragView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("file-drag")
                .size_full()
                .on_drag(self.path.clone(), |_, _, _, cx| cx.new(|_| Empty))
                .external_drag_payload(|path: &PathBuf, _, _| {
                    Some(ExternalDragPayload::Files(FileDragPaths::new([(
                        path.clone(),
                        true,
                    )])))
                })
                .on_drag_move({
                    let observed_drag_moves = self.observed_drag_moves.clone();
                    move |event: &DragMoveEvent<PathBuf>, _, _| {
                        observed_drag_moves.borrow_mut().push(event.event.position);
                    }
                })
                .on_drop({
                    let observed_drops = self.observed_drops.clone();
                    move |path: &PathBuf, _, _| observed_drops.borrow_mut().push(path.clone())
                })
        }
    }

    #[gpui::test]
    fn file_drag_is_promoted_once_and_restored_in_source_window(cx: &mut TestAppContext) {
        struct Drag {
            window: AnyWindowHandle,
            observed_drag_moves: Rc<RefCell<Vec<Point<Pixels>>>>,
            observed_drops: Rc<RefCell<Vec<PathBuf>>>,
        }

        fn start_drag(cx: &mut TestAppContext, path: PathBuf, platform_result: bool) -> Drag {
            let observed_drag_moves = Rc::new(RefCell::new(Vec::new()));
            let observed_drops = Rc::new(RefCell::new(Vec::new()));
            let window: AnyWindowHandle = cx
                .add_window({
                    let observed_drag_moves = observed_drag_moves.clone();
                    let observed_drops = observed_drops.clone();
                    move |_, _| FileDragView {
                        path,
                        observed_drag_moves,
                        observed_drops,
                    }
                })
                .into();
            cx.test_window(window)
                .set_start_external_drag_result(platform_result);

            let update_result = cx.update_window(window, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.dispatch_event(
                    MouseDownEvent {
                        position: point(px(10.), px(10.)),
                        button: MouseButton::Left,
                        modifiers: Default::default(),
                        click_count: 1,
                        first_mouse: false,
                    }
                    .to_platform_input(),
                    cx,
                );
                window.dispatch_event(
                    MouseMoveEvent {
                        position: point(px(20.), px(20.)),
                        pressed_button: Some(MouseButton::Left),
                        modifiers: Default::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
                assert!(cx.active_drag.is_some());
            });
            assert!(
                update_result.is_ok(),
                "failed to start drag: {update_result:?}"
            );

            assert!(cx.test_window(window).external_drag_files().is_empty());
            Drag {
                window,
                observed_drag_moves,
                observed_drops,
            }
        }

        let successful_path = PathBuf::from("/tmp/successful-drag");
        let successful = start_drag(cx, successful_path.clone(), true);
        let outside_position = point(px(-1.), px(20.));
        let update_result = cx.update_window(successful.window, |_, window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position: outside_position,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(cx.active_drag.is_none());
        });
        assert!(
            update_result.is_ok(),
            "failed to promote drag: {update_result:?}"
        );
        assert_eq!(
            cx.test_window(successful.window).external_drag_files(),
            [(successful_path.clone(), true)]
        );
        // Views must still see the move that leaves the window, otherwise they never learn to tear
        // down the drag state they built up while the pointer was inside.
        assert_eq!(
            successful.observed_drag_moves.borrow().last(),
            Some(&outside_position)
        );

        let first_destination_exit_count = Rc::new(Cell::new(0));
        let first_destination: AnyWindowHandle = cx
            .add_window({
                let first_destination_exit_count = first_destination_exit_count.clone();
                move |_, _| FileDropExitView(first_destination_exit_count)
            })
            .into();
        let second_destination_exit_count = Rc::new(Cell::new(0));
        let second_destination: AnyWindowHandle = cx
            .add_window({
                let second_destination_exit_count = second_destination_exit_count.clone();
                move |_, _| FileDropExitView(second_destination_exit_count)
            })
            .into();
        let reentry_position = point(px(30.), px(30.));
        let external_paths = || ExternalPaths([successful_path.clone()].into_iter().collect());
        let update_result = cx.update_window(first_destination, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                FileDropEvent::Entered {
                    position: reentry_position,
                    paths: external_paths(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(
                cx.active_drag
                    .as_ref()
                    .is_some_and(|drag| drag.value.downcast_ref::<ExternalPaths>().is_some())
            );
            window.dispatch_event(FileDropEvent::Exited.to_platform_input(), cx);
            assert!(cx.active_drag.is_none());
            assert_eq!(first_destination_exit_count.get(), 1);
            assert_eq!(second_destination_exit_count.get(), 0);
        });
        assert!(
            update_result.is_ok(),
            "failed to handle drag in first destination window: {update_result:?}"
        );

        let update_result = cx.update_window(second_destination, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                PlatformInput::KeyDown(KeyDownEvent {
                    keystroke: Keystroke::parse("down").expect("valid keystroke"),
                    is_held: false,
                    prefer_character_input: false,
                }),
                cx,
            );
            window.dispatch_event(
                FileDropEvent::Entered {
                    position: reentry_position,
                    paths: external_paths(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(
                cx.active_drag
                    .as_ref()
                    .is_some_and(|drag| drag.value.downcast_ref::<ExternalPaths>().is_some())
            );
            assert_eq!(first_destination_exit_count.get(), 1);
            assert_eq!(second_destination_exit_count.get(), 0);

            window.dispatch_event(FileDropEvent::Exited.to_platform_input(), cx);
            assert!(cx.active_drag.is_none());
            assert_eq!(first_destination_exit_count.get(), 1);
            assert_eq!(second_destination_exit_count.get(), 1);
        });
        assert!(
            update_result.is_ok(),
            "failed to handle drag in second destination window: {update_result:?}"
        );

        let update_result = cx.update_window(successful.window, |_, window, cx| {
            window.dispatch_event(
                FileDropEvent::Entered {
                    position: reentry_position,
                    paths: external_paths(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(
                cx.active_drag
                    .as_ref()
                    .is_some_and(|drag| drag.value.downcast_ref::<PathBuf>().is_some())
            );
            assert_eq!(
                successful.observed_drag_moves.borrow().last(),
                Some(&reentry_position)
            );

            window.dispatch_event(FileDropEvent::Exited.to_platform_input(), cx);
            assert!(cx.active_drag.is_none());

            window.dispatch_event(
                FileDropEvent::Entered {
                    position: reentry_position,
                    paths: external_paths(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(
                cx.active_drag
                    .as_ref()
                    .is_some_and(|drag| drag.value.downcast_ref::<PathBuf>().is_some())
            );

            window.dispatch_event(
                FileDropEvent::Submit {
                    position: reentry_position,
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(
                successful.observed_drops.borrow().as_slice(),
                std::slice::from_ref(&successful_path)
            );
            assert!(cx.active_drag.is_none());

            window.dispatch_event(FileDropEvent::Exited.to_platform_input(), cx);
            assert!(cx.active_drag.is_none());
            window.dispatch_event(FileDropEvent::Ended.to_platform_input(), cx);
            assert!(cx.active_drag.is_none());

            window.dispatch_event(
                FileDropEvent::Entered {
                    position: reentry_position,
                    paths: external_paths(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(
                cx.active_drag
                    .as_ref()
                    .is_some_and(|drag| drag.value.downcast_ref::<ExternalPaths>().is_some())
            );
            window.dispatch_event(FileDropEvent::Exited.to_platform_input(), cx);
        });
        assert!(
            update_result.is_ok(),
            "failed to restore drag in source window: {update_result:?}"
        );

        let cancelled_path = PathBuf::from("/tmp/cancelled-drag");
        let cancelled = start_drag(cx, cancelled_path.clone(), true);
        let update_result = cx.update_window(cancelled.window, |_, window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position: outside_position,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(cx.active_drag.is_none());

            window.dispatch_event(
                FileDropEvent::Entered {
                    position: reentry_position,
                    paths: ExternalPaths([cancelled_path].into_iter().collect()),
                }
                .to_platform_input(),
                cx,
            );
            assert!(
                cx.active_drag
                    .as_ref()
                    .is_some_and(|drag| drag.value.downcast_ref::<PathBuf>().is_some())
            );
            assert!(cx.stop_active_drag(window));
            assert!(cx.active_drag.is_none());
        });
        assert!(
            update_result.is_ok(),
            "failed to cancel restored drag: {update_result:?}"
        );
        assert!(!cx.update(|cx| cx.end_platform_drag(cancelled.window.window_id())));

        let removed_path = PathBuf::from("/tmp/removed-window-drag");
        let removed = start_drag(cx, removed_path, true);
        let removed_window_id = removed.window.window_id();
        let update_result = cx.update_window(removed.window, |_, window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position: outside_position,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            assert!(cx.active_drag.is_none());
            window.remove_window();
        });
        assert!(
            update_result.is_ok(),
            "failed to remove drag source window: {update_result:?}"
        );
        assert!(!cx.update(|cx| cx.end_platform_drag(removed_window_id)));

        let failed_path = PathBuf::from("/tmp/failed-drag");
        let failed = start_drag(cx, failed_path.clone(), false);
        let update_result = cx.update_window(failed.window, |_, window, cx| {
            for x_position in [-1., -2.] {
                window.dispatch_event(
                    MouseMoveEvent {
                        position: point(px(x_position), px(20.)),
                        pressed_button: Some(MouseButton::Left),
                        modifiers: Default::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
            }
            assert!(cx.active_drag.is_some());
        });
        assert!(
            update_result.is_ok(),
            "failed to retain drag after platform failure: {update_result:?}"
        );
        assert_eq!(
            cx.test_window(failed.window).external_drag_files(),
            [(failed_path, true)]
        );
    }

    struct FocusForwarder {
        a: FocusHandle,
        b: FocusHandle,
    }

    impl Render for FocusForwarder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(div().w(px(50.)).h(px(50.)).track_focus(&self.a))
                .child(div().w(px(50.)).h(px(50.)).track_focus(&self.b))
        }
    }

    /// When a focus listener moves focus again (e.g. a dock forwarding focus to its
    /// active panel), the resulting focus events must be dispatched without waiting
    /// for an unrelated redraw of the window.
    #[gpui::test]
    fn focus_listener_entity_notify_schedules_the_next_frame(cx: &mut TestAppContext) {
        struct FocusNotify {
            focus: FocusHandle,
            notified: bool,
        }
        impl Render for FocusNotify {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().track_focus(&self.focus).child(if self.notified {
                    "Focused"
                } else {
                    "Ready"
                })
            }
        }
        let window = cx.add_window(|window, cx| {
            let focus = cx.focus_handle();
            cx.on_focus(&focus, window, |this: &mut FocusNotify, _, cx| {
                this.notified = true;
                cx.notify();
            })
            .detach();
            FocusNotify {
                focus,
                notified: false,
            }
        });
        window
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        cx.executor().run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        let platform = cx.test_window(window.into());
        cx.update_window(window.into(), |root, window, cx| {
            let root = root.downcast::<FocusNotify>().unwrap();
            let focus = root.read(cx).focus.clone();
            focus.focus(window, cx);
            let before = platform.frame_wake_count();
            window.draw(cx).clear(cx);
            assert!(
                root.read(cx).notified,
                "focus listener must update its view during draw"
            );
            assert!(
                window.invalidator.is_dirty(),
                "entity notify during the focus phase must schedule another frame"
            );
            assert!(
                platform.frame_wake_count() > before,
                "focus-phase notification must wake the platform"
            );
        })
        .unwrap();
    }

    #[gpui::test]
    fn test_focus_moved_by_focus_listener_is_dispatched(cx: &mut TestAppContext) {
        let b_focus_count = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let b_focus_count = b_focus_count.clone();
            move |window, cx| {
                let a = cx.focus_handle();
                let b = cx.focus_handle();
                cx.on_focus(&a, window, |this: &mut FocusForwarder, window, cx| {
                    let b = this.b.clone();
                    window.focus(&b, cx);
                })
                .detach();
                cx.on_focus(&b, window, move |_, _, _| {
                    b_focus_count.set(b_focus_count.get() + 1);
                })
                .detach();
                FocusForwarder { a, b }
            }
        });

        window
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        cx.executor().run_until_parked();

        window
            .update(cx, |this, window, cx| {
                let a = this.a.clone();
                window.focus(&a, cx);
            })
            .unwrap();
        cx.executor().run_until_parked();

        window
            .update(cx, |this, window, _| {
                assert!(this.b.is_focused(window));
            })
            .unwrap();
        assert_eq!(b_focus_count.get(), 1);
    }

    #[gpui::test]
    fn claimed_touch_drag_receives_movement_and_release(cx: &mut TestAppContext) {
        let events = Rc::new(RefCell::new(Vec::new()));
        let window = cx.add_window({
            let events = events.clone();
            move |_, _| TouchDragListener { events }
        });
        let touch = TouchId(1);

        dispatch_touch(window, cx, touch, TouchPhase::Started, 10.);
        dispatch_touch(window, cx, touch, TouchPhase::Moved, 30.);
        dispatch_touch(window, cx, touch, TouchPhase::Ended, 40.);

        assert_eq!(
            events.borrow().as_slice(),
            [
                (TouchPhase::Started, px(10.)),
                (TouchPhase::Moved, px(30.)),
                (TouchPhase::Ended, px(40.)),
            ]
        );
    }

    #[gpui::test]
    fn back_gesture_is_claimed_by_the_innermost_listener(cx: &mut TestAppContext) {
        let claims = Rc::new(RefCell::new(Vec::new()));
        let window = cx.add_window({
            let claims = claims.clone();
            move |_, _| BackListeners { claims }
        });
        let dispatch_back = |cx: &mut TestAppContext, x: f32| {
            window
                .update(cx, |_, window, cx| {
                    window
                        .dispatch_event(
                            BackGestureEvent {
                                phase: BackGesturePhase::Started,
                                start_position: point(px(x), px(10.)),
                                progress: 0.,
                            }
                            .to_platform_input(),
                            cx,
                        )
                        .default_prevented
                })
                .unwrap()
        };
        assert!(dispatch_back(cx, 10.));
        assert!(dispatch_back(cx, 80.));
        assert!(!dispatch_back(cx, 150.));
        assert_eq!(claims.borrow().as_slice(), ["inner", "outer"]);
    }

    struct BackListeners {
        claims: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Render for BackListeners {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let claim = |name: &'static str| {
                let claims = self.claims.clone();
                move |_: &BackGestureEvent, _: &mut Window, _: &mut crate::App| {
                    claims.borrow_mut().push(name)
                }
            };
            div().size_full().child(
                div()
                    .w(px(100.))
                    .h_full()
                    .on_back_gesture(claim("outer"))
                    .child(div().w(px(50.)).h_full().on_back_gesture(claim("inner"))),
            )
        }
    }

    struct TouchDragListener {
        events: Rc<RefCell<Vec<(TouchPhase, Pixels)>>>,
    }

    impl Render for TouchDragListener {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let events = self.events.clone();
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, _cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        events.borrow_mut().push((event.phase, event.position.x));
                        if event.phase == TouchPhase::Started {
                            window.prevent_default();
                        }
                    });
                },
            )
        }
    }

    #[gpui::test]
    fn long_press_is_claimed_only_when_started_prevents_default(cx: &mut TestAppContext) {
        for response in [
            LongPressResponse::PreventDefault,
            LongPressResponse::StopPropagation,
            LongPressResponse::None,
        ] {
            let phases = Rc::new(RefCell::new(Vec::new()));
            let window = cx.add_window({
                let phases = phases.clone();
                move |_, _| LongPressListener { phases, response }
            });
            dispatch_touch(window, cx, TouchId(1), TouchPhase::Started, 0.);
            cx.executor().advance_clock(Duration::from_millis(501));
            cx.executor().run_until_parked();
            window
                .update(cx, |_, window, _| {
                    assert_eq!(
                        window.long_press_capture.is_some(),
                        response == LongPressResponse::PreventDefault
                    );
                })
                .unwrap();
            dispatch_touch(window, cx, TouchId(1), TouchPhase::Moved, 2.);
            dispatch_touch(window, cx, TouchId(1), TouchPhase::Ended, 2.);
            window
                .update(cx, |_, window, _| {
                    assert!(window.long_press_capture.is_none());
                })
                .unwrap();

            let phases = phases.borrow();
            if response == LongPressResponse::PreventDefault {
                assert_eq!(
                    phases.as_slice(),
                    [TouchPhase::Started, TouchPhase::Moved, TouchPhase::Ended]
                );
            } else {
                assert_eq!(phases.as_slice(), [TouchPhase::Started]);
            }
        }
    }

    #[gpui::test]
    fn stale_default_prevention_does_not_claim_long_press(cx: &mut TestAppContext) {
        let phases = Rc::new(RefCell::new(Vec::new()));
        let window = cx.add_window({
            let phases = phases.clone();
            move |_, _| LongPressListener {
                phases,
                response: LongPressResponse::None,
            }
        });
        window
            .update(cx, |_, window, _| {
                window.prevent_default();
            })
            .unwrap();

        dispatch_touch(window, cx, TouchId(1), TouchPhase::Started, 0.);
        cx.executor().advance_clock(Duration::from_millis(501));
        cx.executor().run_until_parked();
        dispatch_touch(window, cx, TouchId(1), TouchPhase::Moved, 2.);

        assert_eq!(phases.borrow().as_slice(), [TouchPhase::Started]);
    }

    #[gpui::test]
    fn resolved_touch_cancels_scheduled_long_press(cx: &mut TestAppContext) {
        for (phase, position) in [
            (TouchPhase::Ended, 0.),
            (TouchPhase::Cancelled, 0.),
            (TouchPhase::Moved, 20.),
        ] {
            let phases = Rc::new(RefCell::new(Vec::new()));
            let window = cx.add_window({
                let phases = phases.clone();
                move |_, _| LongPressListener {
                    phases,
                    response: LongPressResponse::PreventDefault,
                }
            });
            dispatch_touch(window, cx, TouchId(1), TouchPhase::Started, 0.);
            dispatch_touch(window, cx, TouchId(1), phase, position);
            cx.executor().advance_clock(Duration::from_millis(501));
            cx.executor().run_until_parked();

            assert!(phases.borrow().is_empty(), "{phase:?} allowed long press");
        }
    }

    #[gpui::test]
    fn stale_long_press_timer_cannot_affect_replacement_touch(cx: &mut TestAppContext) {
        let phases = Rc::new(RefCell::new(Vec::new()));
        let window = cx.add_window({
            let phases = phases.clone();
            move |_, _| LongPressListener {
                phases,
                response: LongPressResponse::PreventDefault,
            }
        });
        let first_touch = TouchId(1);
        dispatch_touch(window, cx, first_touch, TouchPhase::Started, 0.);
        cx.executor().advance_clock(Duration::from_millis(250));
        dispatch_touch(window, cx, first_touch, TouchPhase::Cancelled, 0.);
        dispatch_touch(window, cx, TouchId(2), TouchPhase::Started, 10.);

        cx.executor().advance_clock(Duration::from_millis(251));
        cx.executor().run_until_parked();
        assert!(phases.borrow().is_empty());

        cx.executor().advance_clock(Duration::from_millis(250));
        cx.executor().run_until_parked();
        assert_eq!(phases.borrow().as_slice(), [TouchPhase::Started]);
    }

    #[gpui::test]
    fn test_underline_exclusions_preserve_device_geometry(cx: &mut TestAppContext) {
        test_underline_paint_at_scales(cx, |window| {
            let (numerator, denominator) = match window.scale_factor() {
                1.0 => (1, 1),
                1.25 => (5, 4),
                1.5 => (3, 2),
                2.0 => (2, 1),
                3.0 => (3, 1),
                scale => panic!("unexpected scale {scale}"),
            };
            let snap = |quarters: i32| {
                let scaled = quarters * numerator;
                let divisor = 4 * denominator;
                let rounded =
                    scaled.abs() / divisor + i32::from(2 * (scaled.abs() % divisor) > divisor);
                ScaledPixels((scaled.signum() * rounded) as f32)
            };
            let stroke = |quarters| {
                if quarters == 0 {
                    ScaledPixels(0.)
                } else {
                    snap(quarters).max(ScaledPixels(1.))
                }
            };

            for origin in [-101, -3, -2, -1, 0, 1, 2, 3, 101] {
                for width in [0, 1, 3, 84] {
                    for thickness in [0, 1, 4, 7] {
                        for wavy in [false, true] {
                            let style = UnderlineStyle {
                                thickness: px(thickness as f32 / 4.),
                                color: Some(hsla(0.25, 0.5, 0.75, 0.5)),
                                wavy,
                            };
                            let bounds = Bounds::new(
                                point(snap(origin), snap(-origin)),
                                size(
                                    stroke(width),
                                    stroke(thickness) * if wavy { 3. } else { 1. },
                                ),
                            );
                            let origin = point(px(origin as f32 / 4.), px(-origin as f32 / 4.));
                            let width = px(width as f32 / 4.);
                            assert_eq!(window.underline_bounds(origin, width, &style), bounds);
                            let original = paint_test_underlines(window, |window| {
                                window.paint_underline(origin, width, &style);
                            })
                            .to_vec();
                            assert_eq!(original.len(), usize::from(!bounds.is_empty()));
                            if let Some(underline) = original.first() {
                                assert_eq!(underline.bounds, bounds);
                                assert_eq!(underline.thickness, stroke(thickness));
                                assert_eq!(underline.wavy, wavy.into());
                                assert_eq!(underline.color, hsla(0.25, 0.5, 0.75, 0.5));
                            }

                            let underlines = paint_test_underlines(window, |window| {
                                window.paint_underline_with_exclusions(origin, width, &style, &[]);
                            });
                            assert_eq!(underlines.len(), original.len());
                            for (actual, original) in underlines.iter().zip(&original) {
                                assert_same_underline_geometry(actual, original);
                                assert_eq!(actual.content_mask, original.content_mask);
                            }

                            let left = bounds.left().0 as i32;
                            let right = bounds.right().0 as i32;
                            let exclusions = [
                                (15, 25),
                                (3, 7),
                                (5, 10),
                                (10, 12),
                                (0, 0),
                                (4, 2),
                                (-50, -1),
                                (70, 100),
                            ]
                            .map(|(start, end)| {
                                ScaledPixels((left + start) as f32)
                                    ..ScaledPixels((left + end) as f32)
                            });
                            let underlines = paint_test_underlines(window, |window| {
                                window.paint_underline_with_exclusions(
                                    origin,
                                    width,
                                    &style,
                                    &exclusions,
                                );
                            });
                            let expected = (left..right)
                                .filter(|column| {
                                    !bounds.is_empty()
                                        && !exclusions.iter().any(|span| {
                                            span.contains(&ScaledPixels(*column as f32))
                                        })
                                })
                                .collect::<Vec<_>>();
                            assert_eq!(underline_device_columns(underlines), expected);
                            for underline in underlines {
                                assert_same_underline_geometry(underline, &original[0]);
                            }
                        }
                    }
                }
            }
        });
    }

    #[gpui::test]
    fn test_underline_exclusions_preserve_helvetica_warning_edge(cx: &mut TestAppContext) {
        test_underline_paint_at_scales(cx, |window| {
            if window.scale_factor() != 2.0 {
                return;
            }
            let style = UnderlineStyle {
                thickness: px(1.),
                color: None,
                wavy: true,
            };
            let origin = point(px(2.888_183_8), px(15.357_917));
            let width = px(23.848_145) - origin.x;
            let original = paint_test_underlines(window, |window| {
                window.paint_underline(origin, width, &style);
            })[0];
            assert_eq!(original.bounds.left(), ScaledPixels(6.));
            assert_eq!(original.bounds.right(), ScaledPixels(48.));
            let point_bounds = window.underline_bounds(origin, px(10.829_102), &style);
            assert_eq!(point_bounds.left(), ScaledPixels(6.));
            assert_eq!(point_bounds.right(), ScaledPixels(28.));

            let underlines = paint_test_underlines(window, |window| {
                window.paint_underline_with_exclusions(
                    origin,
                    width,
                    &style,
                    &[point_bounds.left()..point_bounds.right()],
                );
            });
            assert_eq!(underlines.len(), 1);
            assert_same_underline_geometry(&underlines[0], &original);
            assert_eq!(
                underline_device_columns(underlines),
                (28..48).collect::<Vec<_>>()
            );
        });
    }

    #[gpui::test]
    fn test_underline_exclusions_preserve_content_mask_and_opacity(cx: &mut TestAppContext) {
        test_underline_paint_at_scales(cx, |window| {
            let scale = window.scale_factor();
            let original_mask = window.content_mask();
            let original_opacity = window.element_opacity();
            let mask = ContentMask {
                bounds: Bounds::from_corners(point(px(4.), px(10.)), point(px(16.), px(12.))),
            };
            let style = UnderlineStyle {
                thickness: px(2.),
                color: Some(hsla(0.25, 0.5, 0.75, 0.5)),
                wavy: true,
            };
            let origin = point(px(-1.25), px(9.25));
            let width = px(24.);
            window.with_content_mask(Some(mask), |window| {
                window.with_element_opacity(Some(0.5), |window| {
                    window.with_element_opacity(Some(0.5), |window| {
                        let original = paint_test_underlines(window, |window| {
                            window.paint_underline(origin, width, &style);
                        })[0];
                        assert_eq!(original.color, hsla(0.25, 0.5, 0.75, 0.125));
                        let underlines = paint_test_underlines(window, |window| {
                            window.paint_underline_with_exclusions(
                                origin,
                                width,
                                &style,
                                &[ScaledPixels(6. * scale)..ScaledPixels(8. * scale)],
                            );
                        });
                        assert_eq!(underlines.len(), 2);
                        let expected = [(4. * scale, 6. * scale), (8. * scale, 16. * scale)].map(
                            |(left, right)| {
                                Bounds::from_corners(
                                    point(ScaledPixels(left), ScaledPixels((10. * scale).floor())),
                                    point(ScaledPixels(right), ScaledPixels((12. * scale).ceil())),
                                )
                            },
                        );
                        assert_eq!(
                            underlines
                                .iter()
                                .map(|underline| underline.content_mask.bounds)
                                .collect::<Vec<_>>(),
                            expected
                        );
                        for underline in underlines {
                            assert_same_underline_geometry(underline, &original);
                        }
                    });
                });
            });
            assert_eq!(window.content_mask(), original_mask);
            assert_eq!(window.element_opacity(), original_opacity);
        });
    }

    #[gpui::test]
    fn test_underline_exclusions_adversarial_permutations(cx: &mut TestAppContext) {
        test_underline_paint_at_scales(cx, |window| {
            let style = UnderlineStyle {
                thickness: px(1.),
                color: None,
                wavy: true,
            };
            let origin = point(px(-4.), px(-1.));
            let width = px(8.);
            let left = (-4. * window.scale_factor()) as i32;
            let right = (4. * window.scale_factor()) as i32;
            let endpoints = [-16, -8, -1, 0, 1, 8, 16];
            for first_start in endpoints {
                for first_end in endpoints {
                    for second_start in endpoints {
                        for second_end in endpoints {
                            let exclusions = [first_start..first_end, second_start..second_end];
                            let expected = (left..right)
                                .filter(|column| {
                                    !exclusions.iter().any(|span| span.contains(column))
                                })
                                .collect::<Vec<_>>();
                            let exclusions = exclusions.map(|span| {
                                ScaledPixels(span.start as f32)..ScaledPixels(span.end as f32)
                            });
                            let underlines = paint_test_underlines(window, |window| {
                                window.paint_underline_with_exclusions(
                                    origin,
                                    width,
                                    &style,
                                    &exclusions,
                                );
                            });
                            assert_eq!(
                                underline_device_columns(underlines),
                                expected,
                                "{exclusions:?}"
                            );
                        }
                    }
                }
            }
        });
    }

    #[derive(Clone, Copy, PartialEq)]
    enum LongPressResponse {
        PreventDefault,
        StopPropagation,
        None,
    }

    struct LongPressListener {
        phases: Rc<RefCell<Vec<TouchPhase>>>,
        response: LongPressResponse,
    }

    impl Render for LongPressListener {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let entity = cx.entity();
            let phases = self.phases.clone();
            let response = self.response;
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        phases.borrow_mut().push(event.phase);
                        match response {
                            LongPressResponse::PreventDefault => {
                                window.capture_long_press(&entity);
                                window.prevent_default();
                            }
                            LongPressResponse::StopPropagation => cx.stop_propagation(),
                            LongPressResponse::None => {}
                        }
                    });
                },
            )
        }
    }

    struct UnderlineTestView(Rc<dyn Fn(&mut Window)>);

    impl Render for UnderlineTestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let paint = self.0.clone();
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    window.content_mask_stack.push(ContentMask {
                        bounds: Bounds::from_corners(
                            point(px(-1000.), px(-1000.)),
                            point(px(1000.), px(1000.)),
                        ),
                    });
                    paint(window);
                    window.content_mask_stack.pop();
                },
            )
            .size_full()
        }
    }

    fn test_underline_paint_at_scales(
        cx: &mut TestAppContext,
        paint: impl Fn(&mut Window) + 'static,
    ) {
        let window = cx.add_window(move |_, _| UnderlineTestView(Rc::new(paint)));
        for scale in [1., 1.25, 1.5, 2., 3.] {
            cx.simulate_window_scale_factor_change(window.into(), scale);
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
        }
    }

    fn paint_test_underlines(window: &mut Window, paint: impl FnOnce(&mut Window)) -> &[Underline] {
        window.next_frame.scene.clear();
        paint(window);
        &window.next_frame.scene.underlines
    }

    fn assert_same_underline_geometry(actual: &Underline, expected: &Underline) {
        assert_eq!(actual.bounds, expected.bounds);
        assert_eq!(actual.thickness, expected.thickness);
        assert_eq!(actual.wavy, expected.wavy);
        assert_eq!(actual.color, expected.color);
        assert_eq!(actual.pad, expected.pad);
    }

    fn underline_device_columns(underlines: &[Underline]) -> Vec<i32> {
        underlines
            .iter()
            .flat_map(|underline| {
                let bounds = underline.bounds.intersect(&underline.content_mask.bounds);
                bounds.left().0 as i32..bounds.right().0 as i32
            })
            .collect()
    }

    fn dispatch_touch<T: 'static>(
        window: crate::WindowHandle<T>,
        cx: &mut TestAppContext,
        id: TouchId,
        phase: TouchPhase,
        x: f32,
    ) {
        window
            .update(cx, |_, window, cx| {
                window.dispatch_event(
                    TouchEvent {
                        id,
                        phase,
                        position: point(px(x), px(0.)),
                        predicted_position: None,
                        force: None,
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
    }
}

#[cfg(all(test, any(feature = "inspector", debug_assertions)))]
mod inspector_tests {
    use super::*;
    use crate::{
        DivInspectorState, InspectorElementId, MouseDownEvent, StyleRefinement, TestAppContext, div,
    };

    #[gpui::test]
    fn inspector_only_tracks_its_open_window(cx: &mut TestAppContext) {
        let windows = [
            cx.add_window(|_, cx| InspectorTestRoot {
                child: cx.new(|_| InspectorTestView::default()),
            }),
            cx.add_window(|_, cx| InspectorTestRoot {
                child: cx.new(|_| InspectorTestView::default()),
            }),
        ];
        for window in windows {
            assert_closed_inspector(window.into(), cx);
        }
        for _ in 0..2 {
            cx.update_window(windows[0].into(), |root, window, cx| {
                let root = root.downcast::<InspectorTestRoot>().expect("test root");
                let child_widths = root.read(cx).child.read(cx).child_widths.clone();
                window.toggle_inspector(cx);
                window.draw(cx).clear(cx);
                assert_eq!(child_widths.borrow().as_slice(), &[px(10.); 3]);
                let path = window
                    .rendered_frame
                    .next_inspector_instance_ids
                    .iter()
                    .find_map(|(path, count)| (*count == 3).then(|| path.clone()))
                    .expect("anonymous siblings share an inspector path");
                let selected_id = InspectorElementId {
                    path,
                    instance_id: 1,
                };
                let position = window
                    .rendered_frame
                    .hitboxes
                    .iter()
                    .find(|hitbox| {
                        window.rendered_frame.inspector_hitboxes.get(&hitbox.id)
                            == Some(&selected_id)
                    })
                    .expect("middle sibling is pickable")
                    .bounds
                    .center();
                window.simulate_mouse_move(position, cx);
                window.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        position,
                        button: MouseButton::Left,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    }),
                    cx,
                );
                window.dispatch_event(
                    PlatformInput::MouseUp(MouseUpEvent {
                        position,
                        button: MouseButton::Left,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    }),
                    cx,
                );
                assert!(!window.is_inspector_picking(cx));
                assert_eq!(
                    window
                        .inspector
                        .as_ref()
                        .expect("open inspector")
                        .read(cx)
                        .active_element_id(),
                    Some(&selected_id)
                );
                window.draw(cx).clear(cx);
                window.with_inspector_state::<DivInspectorState, _>(
                    Some(&selected_id),
                    cx,
                    |state, _| {
                        let state = state.as_mut().expect("selected div has style state");
                        assert_eq!(
                            state.base_style.size.width,
                            Some(crate::Length::from(px(10.)))
                        );
                        state.base_style.size.width = Some(crate::Length::from(px(25.)));
                    },
                );
                window.refresh();
                window.draw(cx).clear(cx);
                assert_eq!(
                    child_widths.borrow().as_slice(),
                    &[px(10.), px(25.), px(10.)]
                );
            })
            .expect("pick and edit a cached child");
            assert_closed_inspector(windows[1].into(), cx);
            windows[0]
                .update(cx, |_, window, cx| window.toggle_inspector(cx))
                .expect("close inspector");
            assert_closed_inspector(windows[0].into(), cx);
        }
    }

    struct InspectorTestRoot {
        child: Entity<InspectorTestView>,
    }

    impl Render for InspectorTestRoot {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.child
                .clone()
                .cached(StyleRefinement::default().size(px(100.)))
        }
    }

    #[derive(Default)]
    struct InspectorTestView {
        child_widths: Rc<RefCell<Vec<Pixels>>>,
    }

    impl Render for InspectorTestView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let child_widths = self.child_widths.clone();
            div()
                .on_children_prepainted(move |bounds, _, _| {
                    *child_widths.borrow_mut() =
                        bounds.iter().map(|bounds| bounds.size.width).collect();
                })
                .with_dynamic_prepaint_order(|_, _| SmallVec::from_iter([2, 0, 1]))
                .id("inspector-root")
                .flex()
                .children((0..3).map(|_| div().size(px(10.)).flex_shrink_0()))
        }
    }

    fn assert_closed_inspector(window: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(window, |root, window, cx| {
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            let root = root.downcast::<InspectorTestRoot>().expect("test root");
            assert_eq!(
                root.read(cx)
                    .child
                    .read(cx)
                    .child_widths
                    .borrow()
                    .as_slice(),
                &[px(10.); 3]
            );
            for frame in [&window.rendered_frame, &window.next_frame] {
                assert_eq!(frame.next_inspector_instance_ids.capacity(), 0);
                assert_eq!(frame.inspector_hitboxes.capacity(), 0);
            }
        })
        .expect("closed inspector has no bookkeeping and no style overrides");
    }
}

#[cfg(test)]
mod element_context_tests {
    use super::*;
    use crate::TestAppContext;
    #[derive(Clone, PartialEq, Debug)]
    struct State(bool);
    #[gpui::test]
    fn typed_contexts_shadow_restore_and_do_not_escape_windows(cx: &mut TestAppContext) {
        let first = cx.add_empty_window();
        first.update(|w, _| {
            assert!(w.element_context::<State>().is_none());
            w.with_element_context(State(true), |w| {
                assert_eq!(w.element_context::<State>(), Some(&State(true)));
                w.with_element_context("other type", |w| {
                    assert_eq!(w.element_context::<State>(), Some(&State(true)));
                    assert_eq!(w.element_context::<&str>(), Some(&"other type"));
                    w.with_element_context(State(false), |w| {
                        assert_eq!(w.element_context::<State>(), Some(&State(false)))
                    });
                    assert_eq!(w.element_context::<State>(), Some(&State(true)));
                });
                assert!(w.element_context::<&str>().is_none());
            });
            assert!(w.element_context::<State>().is_none());
        });
        let second = cx.add_empty_window();
        second.update(|w, _| assert!(w.element_context::<State>().is_none()));
    }
    #[test]
    fn context_snapshot_equality_uses_types_and_values() {
        let a = ElementContextSnapshot(vec![Rc::new(State(true)), Rc::new(10u32)]);
        let same = ElementContextSnapshot(vec![Rc::new(State(true)), Rc::new(10u32)]);
        let changed = ElementContextSnapshot(vec![Rc::new(State(false)), Rc::new(10u32)]);
        let other_type = ElementContextSnapshot(vec![Rc::new(State(true)), Rc::new(10u64)]);
        assert!(a == same);
        assert!(!(a == changed));
        assert!(!(a == other_type));
    }
}

#[cfg(test)]
mod window_owned_state_tests {
    use super::*;
    use crate::interactive::InputEvent;
    use crate::{
        Hitbox, HitboxBehavior, ScrollHandle, StyleRefinement, TestAppContext, canvas, deferred, div, fill, rgb,
    };

    #[test]
    fn sticky_axis_insets_preserve_auto_and_release_at_both_containing_edges() {
        let p = |value: f32| px(value);
        assert_eq!(sticky_axis_offset(p(-40.)..p(-20.), p(-80.)..p(200.), p(0.)..p(100.), (None, None)), p(0.));
        assert_eq!(sticky_axis_offset(p(-40.)..p(-20.), p(-80.)..p(200.), p(0.)..p(100.), (Some(p(5.)), None)), p(45.));
        assert_eq!(sticky_axis_offset(p(200.)..p(220.), p(0.)..p(400.), p(0.)..p(100.), (None, Some(p(10.)))), p(-130.));
        assert_eq!(sticky_axis_offset(p(-50.)..p(100.), p(-100.)..p(300.), p(0.)..p(100.), (Some(p(10.)), Some(p(10.)))), p(60.));
        assert_eq!(sticky_axis_offset(p(-120.)..p(-100.), p(-160.)..p(0.), p(0.)..p(100.), (Some(p(0.)), None)), p(100.));
    }

    #[gpui::test]
    fn sticky_preserves_flow_tracks_scroll_and_stops_at_its_containing_block(
        cx: &mut TestAppContext,
    ) {
        struct StickyView {
            scroll: ScrollHandle,
            sticky: Rc<Cell<Bounds<Pixels>>>,
            sibling: Rc<Cell<Bounds<Pixels>>>,
            clicks: Rc<Cell<usize>>,
        }
        impl Render for StickyView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let sticky = self.sticky.clone();
                let sibling = self.sibling.clone();
                let clicks = self.clicks.clone();
                let sibling_clicks = clicks.clone();
                div().id("scroll").w(px(200.)).h(px(100.)).flex().flex_col()
                    .overflow_y_scroll().track_scroll(&self.scroll)
                    .child(div().flex_none().flex().flex_col().w_full()
                        .child(div().flex_none().h(px(40.)))
                        .child(div().id("sticky").sticky().top_0().flex_none().h(px(20.)).w_full()
                            .role(accesskit::Role::Button).aria_label("Pinned header")
                            .on_prepainted(move |bounds, window, _| {
                                sticky.set(bounds);
                                if window.is_a11y_active() {
                                    let id = window.element_id_stack.global_id().accesskit_node_id();
                                    assert_eq!(window.a11y.node_bounds.get(&id), Some(&window.element_to_window(bounds)));
                                }
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, _| clicks.set(clicks.get() + 1)))
                        .child(div().flex_none().h(px(100.))
                            .bg(rgb(0x112233))
                            .on_mouse_down(MouseButton::Left, move |_, _, _| sibling_clicks.set(sibling_clicks.get() + 100))
                            .on_prepainted(move |bounds, _, _| sibling.set(bounds))))
                    .child(div().flex_none().h(px(300.)))
            }
        }
        let (view, cx) = cx.add_window_view(|_, _| StickyView {
            scroll: ScrollHandle::new(),
            sticky: Rc::new(Cell::new(Bounds::default())),
            sibling: Rc::new(Cell::new(Bounds::default())),
            clicks: Rc::new(Cell::new(0)),
        });
        cx.update(|w, _| w.simulate_a11y_activation().unwrap());
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.update(|w, _| assert!(w.is_a11y_active()));
        assert_eq!(view.read_with(cx, |v, _| v.sticky.get().origin.y), px(40.));
        assert_eq!(view.read_with(cx, |v, _| v.sibling.get().origin.y), px(60.));
        view.update(cx, |v, cx| { v.scroll.set_offset(point(px(0.), px(-80.))); cx.notify(); });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(view.read_with(cx, |v, _| v.sticky.get().origin.y), px(0.));
        assert_eq!(view.read_with(cx, |v, _| v.sibling.get().origin.y), px(-20.));
        cx.update(|w, cx| w.dispatch_event(crate::MouseDownEvent {
            position: point(px(10.), px(10.)), button: MouseButton::Left,
            ..Default::default()
        }.to_platform_input(), cx));
        assert_eq!(view.read_with(cx, |v, _| v.clicks.get()), 1);
        cx.simulate_event(crate::ScrollEvent {
            position: point(px(10.), px(10.)),
            delta: crate::ScrollDelta::Pixels(point(px(0.), px(-10.))),
            modifiers: Modifiers::default(),
            touch_phase: crate::TouchPhase::Moved,
            source: crate::ScrollSource::Pointer,
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(view.read_with(cx, |v, _| v.scroll.offset().y), px(-90.));
        view.update(cx, |v, cx| { v.scroll.set_offset(point(px(0.), px(-160.))); cx.notify(); });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(view.read_with(cx, |v, _| v.sticky.get().origin.y), px(-20.));
    }

    #[gpui::test]
    fn sticky_keeps_scaled_cached_and_deferred_content_on_the_same_scrollport(
        cx: &mut TestAppContext,
    ) {
        struct Content {
            painted: Rc<Cell<Bounds<Pixels>>>,
            renders: Rc<Cell<usize>>,
        }
        impl Render for Content {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let painted = self.painted.clone();
                deferred(canvas(|_, _, _| (), move |bounds, (), window, cx| {
                    painted.set(window.element_scale.bounds(bounds));
                    window.paint_quad(fill(bounds, rgb(0xff0000)));
                    let _ = cx;
                }).size_full())
            }
        }
        struct ScaledSticky {
            scroll: ScrollHandle,
            content: Entity<Content>,
            bounds: Rc<Cell<Bounds<Pixels>>>,
        }
        impl Render for ScaledSticky {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let bounds = self.bounds.clone();
                div().size(px(200.)).scale(0.75)
                    .child(div().id("port").w(px(120.)).h(px(80.)).overflow_scroll()
                        .track_scroll(&self.scroll)
                        .child(div().flex().flex_col().w(px(400.)).h(px(300.))
                            .child(div().flex_none().h(px(60.)))
                            .child(div().sticky().top(px(6.)).left(px(4.)).flex_none().w(px(40.)).h(px(20.))
                                .on_prepainted(move |rect, window, _| bounds.set(window.element_to_window(rect)))
                                .child(self.content.clone().cached(StyleRefinement::default().size_full())))))
            }
        }
        let painted = Rc::new(Cell::new(Bounds::default()));
        let renders = Rc::new(Cell::new(0));
        let (view, cx) = cx.add_window_view(|_, cx| ScaledSticky {
            scroll: ScrollHandle::new(),
            content: cx.new(|_| Content { painted: painted.clone(), renders: renders.clone() }),
            bounds: Rc::new(Cell::new(Bounds::default())),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        view.update(cx, |view, cx| {
            view.scroll.set_offset(point(px(-100.), px(-120.)));
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let expected = Bounds::new(point(px(28.), px(29.5)), size(px(30.), px(15.)));
        assert_eq!(view.read_with(cx, |view, _| view.bounds.get()), expected);
        assert_eq!(painted.get(), expected);
        let count = renders.get();
        view.update(cx, |view, cx| {
            view.scroll.set_offset(point(px(-110.), px(-130.)));
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(view.read_with(cx, |view, _| view.bounds.get()), expected);
        assert_eq!(renders.get(), count, "An unchanged pinned cached subtree can reuse its drawing");
    }

    #[gpui::test]
    fn tabbable_queries_respect_rendered_order_and_containment_without_moving_focus(
        cx: &mut TestAppContext,
    ) {
        struct FocusQueryView {
            parent: FocusHandle,
            before: FocusHandle,
            after: FocusHandle,
            first: FocusHandle,
            second: FocusHandle,
            deferred_child: FocusHandle,
            non_stop: FocusHandle,
            show_children: bool,
        }
        impl Render for FocusQueryView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(div().track_focus(&self.before))
                    .child(
                        div()
                            .track_focus(&self.parent)
                            .children(self.show_children.then(|| {
                                div()
                                    .child(div().track_focus(&self.second))
                                    .child(div().track_focus(&self.non_stop))
                                    .child(div().track_focus(&self.first))
                                    .child(deferred(div().track_focus(&self.deferred_child)))
                            })),
                    )
                    .child(div().track_focus(&self.after))
            }
        }
        let (view, cx) = cx.add_window_view(|_, cx| FocusQueryView {
            parent: cx.focus_handle().tab_stop(true).tab_index(-1),
            before: cx.focus_handle().tab_stop(true).tab_index(0),
            after: cx.focus_handle().tab_stop(true).tab_index(4),
            first: cx.focus_handle().tab_stop(true).tab_index(1),
            second: cx.focus_handle().tab_stop(true).tab_index(2),
            deferred_child: cx.focus_handle().tab_stop(true).tab_index(3),
            non_stop: cx.focus_handle().tab_stop(false).tab_index(0),
            show_children: true,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        view.update_in(cx, |view, window, cx| {
            view.before.focus(window, cx);
            let generation = window.focus_generation;
            assert_eq!(
                window.first_tabbable_within(&view.parent),
                Some(view.first.clone())
            );
            assert_eq!(window.next_tabbable(&view.first), Some(view.second.clone()));
            assert_eq!(
                window.previous_tabbable(&view.second),
                Some(view.first.clone())
            );
            assert_eq!(
                window.next_tabbable(&view.second),
                Some(view.deferred_child.clone())
            );
            assert_eq!(
                window.next_tabbable(&view.deferred_child),
                Some(view.after.clone())
            );
            assert_eq!(window.next_tabbable(&view.after), Some(view.parent.clone()));
            assert_eq!(
                window.previous_tabbable(&view.parent),
                Some(view.after.clone())
            );
            assert!(view.before.is_focused(window));
            assert_eq!(window.focus_generation, generation);
            view.show_children = false;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        view.update_in(cx, |view, window, _| {
            assert!(window.first_tabbable_within(&view.parent).is_none());
        });
    }

    #[gpui::test]
    fn owned_state_is_typed_stable_window_local_and_released_with_its_window(
        cx: &mut TestAppContext,
    ) {
        let first = cx
            .add_empty_window()
            .update(|window, _| Window::window_handle(window));
        let second = cx
            .add_empty_window()
            .update(|window, _| Window::window_handle(window));
        let initialized = Cell::new(0);
        let weak = cx
            .update_window(first, |_, window, cx| {
                assert!(window.window_state::<RefCell<Vec<u32>>>().is_none());
                let state = window.get_or_insert_window_state(|| {
                    initialized.set(initialized.get() + 1);
                    RefCell::new(vec![1u32])
                });
                let same = window.get_or_insert_window_state::<RefCell<Vec<u32>>>(|| {
                    panic!("existing window state must not be initialized again")
                });
                assert!(Rc::ptr_eq(&state, &same));
                drop(same);
                state.borrow_mut().push(2);
                // No window or state borrow is retained while the callback runs.
                let callback = |window: &mut Window| {
                    window
                        .window_state::<RefCell<Vec<u32>>>()
                        .expect("the window owns the state")
                        .borrow_mut()
                        .push(3);
                };
                callback(window);
                assert_eq!(*state.borrow(), [1, 2, 3]);
                let other_type = window.get_or_insert_window_state(|| 7u64);
                assert_eq!(*other_type, 7);
                window.draw(cx).clear(cx);
                window.draw(cx).clear(cx);
                assert!(Rc::ptr_eq(
                    &state,
                    &window.window_state::<RefCell<Vec<u32>>>().unwrap()
                ));
                Rc::downgrade(&state)
            })
            .unwrap();
        assert_eq!(initialized.get(), 1);
        cx.update_window(second, |_, window, _| {
            assert!(window.window_state::<RefCell<Vec<u32>>>().is_none());
            assert!(window.window_state::<u64>().is_none());
            assert_eq!(*window.get_or_insert_window_state(|| 11u64), 11);
        })
        .unwrap();
        cx.update_window(first, |_, window, _| window.remove_window())
            .unwrap();
        assert!(
            weak.upgrade().is_none(),
            "the removed window releases its state"
        );
    }

    #[gpui::test]
    fn coordinate_mapping_composes_scales_and_translation_without_display_scaling(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        let handle = cx.update(|window, _| Window::window_handle(window));
        cx.simulate_window_scale_factor_change(handle, 2.);
        cx.update(|window, _| {
            assert_eq!(window.scale_factor(), 2.);
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let element = Bounds::new(point(px(20.), px(50.)), size(px(30.), px(10.)));
            window.with_element_scale(point(px(100.), px(200.)), 0.5, |window| {
                window.with_element_translation(point(px(10.), px(20.)), |window| {
                    window.with_element_scale(point(px(40.), px(70.)), 1.5, |window| {
                        let expected =
                            Bounds::new(point(px(60.), px(130.)), size(px(22.5), px(7.5)));
                        assert_eq!(window.element_to_window(element), expected);
                        assert_eq!(window.window_to_element(expected), Some(element));
                    });
                });
            });
            assert_eq!(window.element_to_window(element), element);
            assert_eq!(window.window_to_element(element), Some(element));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn axis_scale_coordinates_compose_with_translation_inverse_and_zero_axes(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        cx.update(|window, _| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let input = Bounds::new(point(px(20.), px(50.)), size(px(30.), px(10.)));
            window.with_element_scale_xy(point(px(100.), px(200.)), point(0.5, 2.), |window| {
                window.with_element_translation(point(px(10.), px(20.)), |window| {
                    let expected = Bounds::new(point(px(65.), px(-60.)), size(px(15.), px(20.)));
                    assert_eq!(window.element_to_window(input), expected);
                    assert_eq!(window.window_to_element(expected), Some(input));
                });
            });
            window.with_element_scale_xy(Point::default(), point(0., 1.), |window| {
                assert_eq!(window.element_to_window(input).size.width, px(0.));
                assert_eq!(window.window_to_element(input), None);
            });
            assert_eq!(window.element_to_window(input), input);
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn same_frame_layout_constraint_invalidates_descendant_measurements_and_caps_minimum(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        let handle = cx.update(|window, _| Window::window_handle(window));
        cx.simulate_window_scale_factor_change(handle, 2.);
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let child = window.request_layout(
                Style {
                    size: size(px(80.).into(), px(200.).into()),
                    flex_shrink: 0.,
                    ..Style::default()
                },
                [],
                cx,
            );
            let constrained = window.request_layout(
                Style {
                    size: size(px(80.).into(), px(200.).into()),
                    min_size: size(px(0.).into(), px(150.).into()),
                    ..Style::default()
                },
                [child],
                cx,
            );
            let ancestor = window.request_layout(Style::default(), [constrained], cx);
            window.compute_layout(
                ancestor,
                size(
                    AvailableSpace::Definite(px(400.)),
                    AvailableSpace::Definite(px(400.)),
                ),
                cx,
            );
            assert_eq!(window.layout_bounds(constrained).size.height, px(200.));
            assert_eq!(window.layout_bounds(child).size.height, px(200.));
            window.with_element_scale(point(px(0.), px(0.)), 1.25, |window| {
                window.constrain_layout(constrained, size(px(100.), px(60.)), cx);
                let bounds = window.layout_bounds(constrained);
                assert_eq!(bounds.size, size(px(80.), px(60.)));
                assert_eq!(
                    window.element_to_window(bounds).size,
                    size(px(100.), px(75.))
                );
                assert_eq!(window.layout_bounds(child).size.height, px(200.));
            });
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn replaceable_layout_maximum_restores_user_relative_limits_and_minimums(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let layout = window.request_layout(
                Style {
                    size: size(px(300.).into(), px(400.).into()),
                    min_size: size(px(0.).into(), px(150.).into()),
                    max_size: size(crate::relative(0.5).into(), px(220.).into()),
                    ..Style::default()
                },
                [],
                cx,
            );
            for (maximum, expected) in [
                (size(px(100.), px(80.)), size(px(50.), px(80.))),
                (size(px(300.), px(200.)), size(px(150.), px(200.))),
                (size(px(500.), px(400.)), size(px(250.), px(220.))),
                (size(px(0.), px(0.)), size(px(0.), px(0.))),
                (size(px(300.), px(200.)), size(px(150.), px(200.))),
            ] {
                window.set_layout_maximum(layout, maximum, maximum, cx);
                assert_eq!(window.layout_bounds(layout).size, expected);
            }
            window.constrain_layout(layout, size(px(500.), px(60.)), cx);
            window.set_layout_maximum(
                layout,
                size(px(500.), px(400.)),
                size(px(500.), px(400.)),
                cx,
            );
            assert_eq!(window.layout_bounds(layout).size.height, px(60.));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn replaceable_layout_maximum_uses_a_fixed_percentage_containing_block(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let layout = window.request_layout(
                Style {
                    size: size(px(600.).into(), px(600.).into()),
                    max_size: size(crate::relative(0.5).into(), crate::relative(0.5).into()),
                    ..Style::default()
                },
                [],
                cx,
            );
            for (cap, expected) in [(400., 400.), (200., 200.), (600., 400.)] {
                window.set_layout_maximum(
                    layout,
                    size(px(cap), px(cap)),
                    size(px(800.), px(800.)),
                    cx,
                );
                assert_eq!(
                    window.layout_bounds(layout).size,
                    size(px(expected), px(expected))
                );
            }
            window.constrain_layout(layout, size(px(300.), px(300.)), cx);
            window.set_layout_maximum(
                layout,
                size(px(600.), px(600.)),
                size(px(1000.), px(1000.)),
                cx,
            );
            assert_eq!(window.layout_bounds(layout).size, size(px(300.), px(300.)));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn atomic_layout_constraints_preserve_minimum_and_legacy_percentage_base(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let containing = size(px(800.), px(800.));
            for minimum_first in [true, false] {
                let child = window.request_layout(
                    Style {
                        size: size(crate::relative(1.).into(), px(20.).into()),
                        ..Style::default()
                    },
                    [],
                    cx,
                );
                let layout = window.request_layout(
                    Style {
                        size: size(px(100.).into(), px(400.).into()),
                        min_size: size(px(80.).into(), px(0.).into()),
                        max_size: size(crate::relative(0.5).into(), px(500.).into()),
                        ..Style::default()
                    },
                    [child],
                    cx,
                );
                if !minimum_first {
                    window.set_layout_maximum(layout, size(px(600.), px(80.)), containing, cx);
                }
                window.set_layout_constraints(
                    layout,
                    crate::LayoutConstraints {
                        minimum: size(Some(px(300.)), None),
                        maximum: size(None, None),
                        containing_block: containing,
                    },
                    cx,
                );
                for (maximum, expected) in [
                    (size(px(600.), px(80.)), size(px(300.), px(80.))),
                    (size(px(600.), px(200.)), size(px(300.), px(200.))),
                    (size(px(250.), px(200.)), size(px(250.), px(200.))),
                    (size(px(600.), px(200.)), size(px(300.), px(200.))),
                ] {
                    window.set_layout_maximum(layout, maximum, containing, cx);
                    assert_eq!(window.layout_bounds(layout).size, expected);
                    assert_eq!(window.layout_bounds(child).size.width, expected.width);
                }
                window.set_layout_constraints(
                    layout,
                    crate::LayoutConstraints {
                        minimum: size(None, None),
                        maximum: size(None, None),
                        containing_block: containing,
                    },
                    cx,
                );
                assert_eq!(window.layout_bounds(layout).size.width, px(100.));
                assert_eq!(window.layout_bounds(child).size.width, px(100.));
            }
            let layout = window.request_layout(
                Style {
                    size: size(px(800.).into(), px(20.).into()),
                    max_size: size(crate::relative(0.25).into(), crate::Length::Auto),
                    ..Style::default()
                },
                [],
                cx,
            );
            window.constrain_layout(layout, containing, cx);
            assert_eq!(window.layout_bounds(layout).size.width, px(200.));
            window.set_layout_constraints(
                layout,
                crate::LayoutConstraints {
                    minimum: size(None, None),
                    maximum: size(None, None),
                    containing_block: size(px(1000.), px(800.)),
                },
                cx,
            );
            assert_eq!(window.layout_bounds(layout).size.width, px(250.));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn preferred_layout_size_shrinks_measured_content_respects_user_floor_and_can_be_removed(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let containing = size(px(800.), px(600.));
            let layout = window.request_measured_layout(
                Style {
                    min_size: size(px(128.).into(), crate::Length::Auto),
                    max_size: size(px(500.).into(), crate::Length::Auto),
                    ..Style::default()
                },
                |known, _, _, _| {
                    let width = known.width.unwrap_or(px(600.));
                    let lines = (600. / f32::from(width).max(1.)).ceil();
                    size(width, px(20. * lines))
                },
            );
            window.compute_layout(layout, containing.map(AvailableSpace::Definite), cx);
            let original = window.layout_bounds(layout).size;
            assert!(original.width > px(220.));
            window.set_layout_preferred_size(layout, size(Some(px(80.)), None), containing, cx);
            assert_eq!(window.layout_bounds(layout).size.width, px(128.));
            window.set_layout_preferred_size(layout, size(Some(px(220.)), None), containing, cx);
            assert_eq!(window.layout_bounds(layout).size.width, px(220.));
            window.set_layout_preferred_size(layout, size(None, None), containing, cx);
            assert_eq!(window.layout_bounds(layout).size, original);
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn preferred_layout_size_keeps_explicit_and_relative_user_sizes_and_later_bounds(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let containing = size(px(800.), px(600.));
            for (width, expected) in [
                (px(240.).into(), px(240.)),
                (crate::relative(0.5).into(), px(400.)),
            ] {
                let layout = window.request_layout(
                    Style {
                        size: size(width, px(20.).into()),
                        ..Style::default()
                    },
                    [],
                    cx,
                );
                window.set_layout_preferred_size(
                    layout,
                    size(Some(px(128.)), None),
                    containing,
                    cx,
                );
                assert_eq!(window.layout_bounds(layout).size.width, expected);
                window.set_layout_maximum(layout, size(px(700.), px(100.)), containing, cx);
                assert_eq!(window.layout_bounds(layout).size.width, expected);
            }
            let layout = window.request_layout(
                Style {
                    min_size: size(px(100.).into(), crate::Length::Auto),
                    size: size(crate::Length::Auto, px(20.).into()),
                    ..Style::default()
                },
                [],
                cx,
            );
            window.set_layout_preferred_size(layout, size(Some(px(180.)), None), containing, cx);
            window.set_layout_constraints(
                layout,
                LayoutConstraints {
                    minimum: size(Some(px(160.)), None),
                    maximum: size(Some(px(300.)), None),
                    containing_block: containing,
                },
                cx,
            );
            assert_eq!(window.layout_bounds(layout).size.width, px(180.));
            window.constrain_layout(layout, size(px(150.), px(100.)), cx);
            assert_eq!(window.layout_bounds(layout).size.width, px(150.));
            window.set_layout_preferred_size(layout, size(Some(px(500.)), None), containing, cx);
            assert_eq!(window.layout_bounds(layout).size.width, px(150.));
            window.set_layout_constraints(
                layout,
                LayoutConstraints {
                    minimum: size(None, None),
                    maximum: size(None, None),
                    containing_block: containing,
                },
                cx,
            );
            assert_eq!(window.layout_bounds(layout).size.width, px(150.));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    struct AxOnlyHidden(AnyElement);
    impl IntoElement for AxOnlyHidden {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for AxOnlyHidden {
        type RequestLayoutState = ();
        type PrepaintState = ();
        fn id(&self) -> Option<ElementId> {
            None
        }
        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }
        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&crate::InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, ()) {
            (
                window.with_a11y_hidden_content(|window| self.0.request_layout(window, cx)),
                (),
            )
        }
        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&crate::InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            window.with_a11y_hidden_content(|window| self.0.prepaint(window, cx));
        }
        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&crate::InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            window.with_a11y_hidden_content(|window| self.0.paint(window, cx));
        }
    }
    #[gpui::test]
    fn ax_only_hidden_scope_excludes_cached_deferred_descendants_and_preserves_pointer_input(
        cx: &mut TestAppContext,
    ) {
        struct Child {
            clicks: usize,
            hovered: bool,
            renders: usize,
        }
        impl Render for Child {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.renders += 1;
                div()
                    .id("hidden-action")
                    .role(crate::Role::Button)
                    .aria_label("Hidden action")
                    .w(px(80.))
                    .h(px(30.))
                    .on_click(cx.listener(|this, _, _, _| this.clicks += 1))
                    .on_hover(cx.listener(|this, hovered, _, _| this.hovered = *hovered))
                    .child(crate::Text::new(
                        "hidden-label".into(),
                        "Hidden child label".into(),
                    ))
            }
        }
        struct Probe {
            hidden: bool,
            child: Entity<Child>,
        }
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let child = deferred(
                    self.child
                        .clone()
                        .cached(crate::StyleRefinement::default().w(px(80.)).h(px(30.))),
                )
                .into_any_element();
                let child = if self.hidden {
                    AxOnlyHidden(child).into_any_element()
                } else {
                    child
                };
                div().relative().child(child).child(
                    div()
                        .id("outside-action")
                        .absolute()
                        .left(px(100.))
                        .top(px(0.))
                        .w(px(80.))
                        .h(px(30.))
                        .role(crate::Role::Button)
                        .aria_label("Outside action"),
                )
            }
        }
        let (view, cx) = cx.add_window_view(|_, cx| Probe {
            hidden: true,
            child: cx.new(|_| Child {
                clicks: 0,
                hovered: false,
                renders: 0,
            }),
        });
        cx.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        cx.run_until_parked();
        let hidden = cx.update(|window, _| window.debug_a11y_tree_json().expect("active AX tree"));
        assert!(!hidden.contains("Hidden action"));
        assert!(!hidden.contains("Hidden child label"));
        assert!(hidden.contains("Outside action"));
        cx.simulate_mouse_move(point(px(20.), px(15.)), None, crate::Modifiers::default());
        cx.simulate_click(point(px(20.), px(15.)), crate::Modifiers::default());
        assert_eq!(view.read_with(cx, |view, cx| view.child.read(cx).clicks), 1);
        assert!(view.read_with(cx, |view, cx| view.child.read(cx).hovered));
        let renders = view.read_with(cx, |view, cx| view.child.read(cx).renders);
        view.update(cx, |view, cx| {
            view.hidden = false;
            cx.notify();
        });
        cx.run_until_parked();
        let visible = cx.update(|window, _| window.debug_a11y_tree_json().expect("active AX tree"));
        assert!(visible.contains("Hidden action"));
        assert!(visible.contains("Hidden child label"));
        assert!(view.read_with(cx, |view, cx| view.child.read(cx).renders) > renders);
        view.update(cx, |view, cx| {
            view.hidden = true;
            cx.notify();
        });
        cx.run_until_parked();
        let hidden_again =
            cx.update(|window, _| window.debug_a11y_tree_json().expect("active AX tree"));
        assert!(!hidden_again.contains("Hidden action"));
        assert!(hidden_again.contains("Outside action"));
    }

    #[gpui::test]
    fn scroll_preflight_consumes_nested_reveal_once(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let prefix = window.request_layout(
                Style {
                    size: size(px(100.).into(), px(100.).into()),
                    flex_shrink: 0.,
                    ..Style::default()
                },
                [],
                cx,
            );
            let target = window.request_layout(
                Style {
                    size: size(px(100.).into(), px(20.).into()),
                    flex_shrink: 0.,
                    ..Style::default()
                },
                [],
                cx,
            );
            let suffix = window.request_layout(
                Style {
                    size: size(px(100.).into(), px(100.).into()),
                    flex_shrink: 0.,
                    ..Style::default()
                },
                [],
                cx,
            );
            let group = window.request_layout(
                Style {
                    display: crate::Display::Flex,
                    flex_direction: crate::FlexDirection::Column,
                    flex_shrink: 0.,
                    ..Style::default()
                },
                [prefix, target, suffix],
                cx,
            );
            let viewport = window.request_layout(
                Style {
                    display: crate::Display::Flex,
                    flex_direction: crate::FlexDirection::Column,
                    size: size(px(100.).into(), px(60.).into()),
                    overflow: point(crate::Overflow::Hidden, crate::Overflow::Scroll),
                    ..Style::default()
                },
                [group],
                cx,
            );
            window.compute_layout(
                viewport,
                size(
                    AvailableSpace::Definite(px(100.)),
                    AvailableSpace::Definite(px(60.)),
                ),
                cx,
            );
            let scroll = ScrollHandle::new();
            let padding = Edges {
                top: px(8.),
                right: px(0.),
                bottom: px(8.),
                left: px(0.),
            };
            scroll.scroll_to_layout(target, crate::ScrollStrategy::Nearest);
            window.prepare_scroll(viewport, &scroll, padding);
            assert_eq!(scroll.bounds().size.height, px(60.));
            assert_eq!(scroll.max_offset().y, px(160.));
            assert_eq!(scroll.offset().y, px(-68.));
            // A later user offset must survive the second preparation. Re-applying
            // the already consumed reveal would incorrectly change this to -92.
            scroll.set_offset(point(px(0.), px(-100.)));
            window.prepare_scroll(viewport, &scroll, padding);
            assert_eq!(scroll.offset().y, px(-100.));
            scroll.scroll_to_layout_at(target, point(px(0.), px(12.)));
            window.prepare_scroll(viewport, &scroll, padding);
            assert_eq!(scroll.offset().y, px(-88.));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[derive(Default)]
    struct Measurements {
        anchor: Option<Bounds<Pixels>>,
        anchor_hitbox: Option<Hitbox>,
        deferred: Option<Bounds<Pixels>>,
        deferred_hitbox: Option<Hitbox>,
    }

    struct CoordinateView {
        scroll: ScrollHandle,
        scale: f32,
        trigger_scroll: ScrollHandle,
        measured: Rc<RefCell<Measurements>>,
    }

    impl Render for CoordinateView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let anchor_measurements = self.measured.clone();
            let deferred_measurements = self.measured.clone();
            let transformed = div()
                .ml(px(20.))
                .mt(px(30.))
                .size(px(100.))
                .scale(self.scale)
                .child(
                    div()
                        .id("coordinate-scroll")
                        .size_full()
                        .flex()
                        .flex_col()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .child(div().h(px(100.)).flex_shrink_0())
                        .child(
                            div()
                                .id("coordinate-anchor")
                                .w(px(20.))
                                .h(px(10.))
                                .scale(1.5)
                                .flex_shrink_0()
                                .flex()
                                .flex_col()
                                .overflow_y_scroll()
                                .track_scroll(&self.trigger_scroll)
                                .on_prepainted(move |bounds, window, _| {
                                    let visual = window.element_to_window(bounds);
                                    let hitbox =
                                        window.insert_hitbox(bounds, HitboxBehavior::Normal);
                                    let mut measured = anchor_measurements.borrow_mut();
                                    measured.anchor = Some(visual);
                                    measured.anchor_hitbox = Some(hitbox);
                                })
                                .child(div().h(px(40.)).flex_shrink_0()),
                        )
                        .child(deferred(
                            canvas(
                                move |_, window, _| {
                                    let anchor = deferred_measurements
                                        .borrow()
                                        .anchor
                                        .expect("the current frame prepaints the anchor first");
                                    let mut desired = anchor;
                                    desired.origin.y += px(8.);
                                    let local = window.window_to_element(desired);
                                    let visual =
                                        local.map(|bounds| window.element_to_window(bounds));
                                    let hitbox = local.map(|bounds| {
                                        window.insert_hitbox(bounds, HitboxBehavior::Normal)
                                    });
                                    let mut measured = deferred_measurements.borrow_mut();
                                    measured.deferred = visual;
                                    measured.deferred_hitbox = hitbox;
                                    local
                                },
                                |_, local, window, _| {
                                    if let Some(bounds) = local {
                                        window.paint_quad(fill(bounds, rgb(0xabcdef)));
                                    }
                                },
                            )
                            .size(px(10.)),
                        ))
                        .child(div().h(px(300.)).flex_shrink_0()),
                );
            div().size_full().child(transformed)
        }
    }

    #[gpui::test]
    fn current_frame_scroll_scale_and_deferred_share_one_visual_coordinate_space(
        cx: &mut TestAppContext,
    ) {
        let measured = Rc::new(RefCell::new(Measurements::default()));
        let scroll = ScrollHandle::new();
        let trigger_scroll = ScrollHandle::new();
        let (view, cx) = cx.add_window_view(|_, _| CoordinateView {
            scroll: scroll.clone(),
            scale: 0.5,
            trigger_scroll: trigger_scroll.clone(),
            measured: measured.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        for (factor, offset, expected) in [
            (
                0.5,
                -30.,
                Bounds::new(point(px(42.5), px(88.75)), size(px(15.), px(7.5))),
            ),
            (
                1.5,
                -60.,
                Bounds::new(point(px(-12.5), px(61.25)), size(px(45.), px(22.5))),
            ),
        ] {
            *measured.borrow_mut() = Measurements::default();
            scroll.set_offset(point(px(0.), px(offset)));
            trigger_scroll.set_offset(point(px(0.), px(offset / 3.)));
            view.update(cx, |view, cx| {
                view.scale = factor;
                cx.notify();
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let measured = measured.borrow();
                assert_eq!(measured.anchor, Some(expected));
                assert_eq!(measured.anchor_hitbox.as_ref().unwrap().bounds, expected);
                let mut desired = expected;
                desired.origin.y += px(8.);
                assert_eq!(measured.deferred, Some(desired));
                assert_eq!(measured.deferred_hitbox.as_ref().unwrap().bounds, desired);
                let expected_paint = desired.scale(window.scale_factor());
                // paint_quad snaps each edge to a device pixel before applying
                // the deferred transform: at most 0.5 * factor device pixels.
                let snap_limit = factor * 0.5 + 0.0001;
                let quads = window.painted_quads();
                assert!(
                    quads.iter().any(|quad| {
                        [
                            quad.bounds.left().0 - expected_paint.left().0,
                            quad.bounds.top().0 - expected_paint.top().0,
                            quad.bounds.right().0 - expected_paint.right().0,
                            quad.bounds.bottom().0 - expected_paint.bottom().0,
                        ]
                        .iter()
                        .all(|difference| difference.abs() <= snap_limit)
                    }),
                    "paint must match hit bounds within pre-transform device-pixel snapping: \
                     factor={factor}, expected={expected_paint:?}, quads={quads:?}"
                );
            });
        }

        *measured.borrow_mut() = Measurements::default();
        view.update(cx, |view, cx| {
            view.scale = 0.;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let measured = measured.borrow();
            assert!(measured.anchor.unwrap().is_empty());
            assert!(measured.anchor_hitbox.as_ref().unwrap().bounds.is_empty());
            assert!(measured.deferred.is_none());
            assert!(measured.deferred_hitbox.is_none());
            assert!(
                window.painted_quads().is_empty(),
                "zero-scale content has no painted area or inverse-positioned content"
            );
        });
    }
    #[gpui::test]
    fn border_box_observers_measure_empty_elements_after_children_and_skip_display_none(
        cx: &mut TestAppContext,
    ) {
        struct ObserverView {
            order: Rc<RefCell<Vec<&'static str>>>,
        }
        impl Render for ObserverView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let empty = self.order.clone();
                let child = self.order.clone();
                let parent = self.order.clone();
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .size(px(20.))
                            .scale(2.)
                            .on_prepainted(move |bounds, window, _| {
                                assert_eq!(bounds.size, size(px(20.), px(20.)));
                                assert_eq!(
                                    window.element_to_window(bounds).size,
                                    size(px(40.), px(40.))
                                );
                                empty.borrow_mut().push("empty");
                            }),
                    )
                    .child(
                        div()
                            .id("observed-parent")
                            .size(px(20.))
                            .on_prepainted(move |_, _, _| parent.borrow_mut().push("parent"))
                            .child(
                                canvas(
                                    move |_, _, _| child.borrow_mut().push("child"),
                                    |_, _, _, _| {},
                                )
                                .size_full(),
                            ),
                    )
                    .child(div().hidden().on_prepainted(|_, _, _| {
                        panic!("display-none elements have no measured border box")
                    }))
            }
        }
        let order = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view(|_, _| ObserverView {
            order: order.clone(),
        });
        cx.update(|window, cx| {
            order.borrow_mut().clear();
            window.draw(cx).clear(cx);
            assert_eq!(*order.borrow(), ["empty", "child", "parent"]);
        });
    }
    struct ClipView {
        clipping: crate::DeferredClipping,
        radius: Pixels,
        scale: f32,
        hitbox: Rc<RefCell<Option<Hitbox>>>,
    }

    impl Render for ClipView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let hitbox = self.hitbox.clone();
            div().size_full().child(
                div()
                    .ml(px(20.))
                    .mt(px(20.))
                    .size(px(40.))
                    .scale(self.scale)
                    .rounded(self.radius)
                    .overflow_hidden()
                    .child(
                        deferred(
                            canvas(
                                move |bounds, window, _| {
                                    *hitbox.borrow_mut() =
                                        Some(window.insert_hitbox(bounds, HitboxBehavior::Normal));
                                    bounds
                                },
                                |_, bounds, window, _| {
                                    window.paint_quad(fill(bounds, rgb(0xabcdef)));
                                },
                            )
                            .size(px(100.)),
                        )
                        .with_clipping(self.clipping),
                    ),
            )
        }
    }

    #[gpui::test]
    fn viewport_deferred_escapes_ancestor_clips_but_preserves_window_edges_and_scale(
        cx: &mut TestAppContext,
    ) {
        let hitbox = Rc::new(RefCell::new(None));
        let window = cx.open_window(size(px(100.), px(100.)), |_, _| ClipView {
            clipping: crate::DeferredClipping::Preserve,
            radius: px(10.),
            scale: 1.5,
            hitbox: hitbox.clone(),
        });
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| {
                let hitbox = hitbox.borrow();
                let hitbox = hitbox.as_ref().unwrap();
                assert_eq!(hitbox.rounded_masks.len(), 1);
                assert!(!hitbox.is_hovered_at(point(px(11.), px(11.)), window));
                assert!(hitbox.is_hovered_at(point(px(30.), px(30.)), window));
                assert!(!hitbox.is_hovered_at(point(px(80.), px(80.)), window));
                assert!(window.rendered_frame.scene.quads.is_empty());
                assert_eq!(window.painted_quads().len(), 1);
            })
            .unwrap();

        window
            .update(cx, |view, _, cx| {
                view.clipping = crate::DeferredClipping::Viewport;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| {
                let hitbox = hitbox.borrow();
                let hitbox = hitbox.as_ref().unwrap();
                let viewport = Bounds::new(Point::default(), size(px(100.), px(100.)));
                assert!(hitbox.rounded_masks.is_empty());
                assert_eq!(hitbox.content_mask.bounds, viewport);
                assert!(hitbox.is_hovered_at(point(px(11.), px(11.)), window));
                assert!(hitbox.is_hovered_at(point(px(80.), px(80.)), window));
                assert!(!hitbox.is_hovered_at(point(px(105.), px(80.)), window));
                let quads = window.painted_quads();
                assert_eq!(quads.len(), 1);
                assert_eq!(
                    quads[0].content_mask.bounds,
                    viewport.scale(window.scale_factor())
                );
                assert_eq!(quads[0].bounds, hitbox.bounds.scale(window.scale_factor()));
                assert_eq!(window.rendered_frame.scene.quads.len(), 1);
            })
            .unwrap();

        window
            .update(cx, |view, _, cx| {
                view.clipping = crate::DeferredClipping::Preserve;
                view.radius = px(0.);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| {
                let hitbox = hitbox.borrow();
                let hitbox = hitbox.as_ref().unwrap();
                assert!(hitbox.rounded_masks.is_empty());
                assert!(
                    hitbox.is_hovered_at(point(px(80.), px(80.)), window),
                    "Preserve does not introduce rectangular capture for an unspecified mask"
                );
            })
            .unwrap();

        *hitbox.borrow_mut() = None;
        window
            .update(cx, |view, _, cx| {
                view.clipping = crate::DeferredClipping::Viewport;
                view.scale = 0.;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| {
                assert!(hitbox.borrow().is_none());
                assert!(window.painted_quads().is_empty());
                assert!(window.rendered_frame.deferred_draws.is_empty());
            })
            .unwrap();
    }

    #[gpui::test]
    fn explicitly_masked_deferred_uses_the_same_rectangle_for_paint_and_hit_testing(
        cx: &mut TestAppContext,
    ) {
        struct ExplicitMaskView {
            hitbox: Rc<RefCell<Option<Hitbox>>>,
        }
        impl Render for ExplicitMaskView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let hitbox = self.hitbox.clone();
                canvas(
                    move |_, window, cx| {
                        let mut element = canvas(
                            move |bounds, window, _| {
                                *hitbox.borrow_mut() =
                                    Some(window.insert_hitbox(bounds, HitboxBehavior::Normal));
                                bounds
                            },
                            |_, bounds, window, _| {
                                window.paint_quad(fill(bounds, rgb(0xabcdef)));
                            },
                        )
                        .size(px(100.))
                        .into_any_element();
                        element.layout_as_root(
                            size(
                                AvailableSpace::Definite(px(100.)),
                                AvailableSpace::Definite(px(100.)),
                            ),
                            window,
                            cx,
                        );
                        window.defer_draw(
                            element,
                            Point::default(),
                            1,
                            Some(ContentMask {
                                bounds: Bounds::new(
                                    point(px(10.), px(20.)),
                                    size(px(30.), px(40.)),
                                ),
                            }),
                        );
                    },
                    |_, _, _, _| {},
                )
                .size_full()
            }
        }
        let hitbox = Rc::new(RefCell::new(None));
        let (_, cx) = cx.add_window_view(|_, _| ExplicitMaskView {
            hitbox: hitbox.clone(),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let hitbox = hitbox.borrow();
            let hitbox = hitbox.as_ref().unwrap();
            let expected = Bounds::new(point(px(10.), px(20.)), size(px(30.), px(40.)));
            assert_eq!(hitbox.content_mask.bounds, expected);
            assert!(hitbox.is_hovered_at(point(px(15.), px(25.)), window));
            assert!(!hitbox.is_hovered_at(point(px(5.), px(5.)), window));
            let quads = window.painted_quads();
            assert_eq!(quads.len(), 1);
            assert_eq!(
                quads[0].content_mask.bounds,
                expected.scale(window.scale_factor())
            );
        });
    }
    #[gpui::test]
    fn simulated_accessibility_actions_use_the_registered_platform_dispatch_path(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            let calls = Rc::new(Cell::new(0));
            let observed = calls.clone();
            window.on_a11y_action(
                accesskit::NodeId(42),
                accesskit::Action::Click,
                move |_, window, _| {
                    observed.set(observed.get() + 1);
                    let state = window.get_or_insert_window_state(|| Cell::new(0u32));
                    state.set(state.get() + 1);
                },
            );
            for _ in 0..2 {
                window.simulate_a11y_action(
                    accesskit::ActionRequest {
                        action: accesskit::Action::Click,
                        target_tree: accesskit::TreeId::ROOT,
                        target_node: accesskit::NodeId(42),
                        data: None,
                    },
                    cx,
                );
            }
            assert_eq!(calls.get(), 2);
            assert_eq!(window.window_state::<Cell<u32>>().unwrap().get(), 2);
        });
    }
    #[gpui::test]
    fn cached_accessibility_nodes_and_actions_survive_an_unchanged_redraw(cx: &mut TestAppContext) {
        struct CachedAction {
            renders: Rc<Cell<usize>>,
            clicks: Rc<Cell<usize>>,
            label: &'static str,
        }
        impl Render for CachedAction {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let clicks = self.clicks.clone();
                div()
                    .id("cached-ax-action")
                    .role(accesskit::Role::Button)
                    .aria_label(self.label)
                    .on_a11y_action(accesskit::Action::Click, move |_, _, _| {
                        clicks.set(clicks.get() + 1);
                    })
            }
        }
        struct CachedPointer {
            renders: Rc<Cell<usize>>,
            clicks: Rc<Cell<usize>>,
        }
        impl Render for CachedPointer {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let clicks = self.clicks.clone();
                div()
                    .id("cached-pointer-action")
                    .size_full()
                    .role(accesskit::Role::Button)
                    .aria_label("Deferred cached action")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            }
        }
        struct Host {
            normal: Entity<CachedAction>,
            deferred: Entity<CachedPointer>,
        }
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(
                        self.normal
                            .clone()
                            .cached(crate::StyleRefinement::default().size(px(80.))),
                    )
                    .child(deferred(
                        self.deferred
                            .clone()
                            .cached(crate::StyleRefinement::default().size(px(80.))),
                    ))
            }
        }
        let renders = Rc::new(Cell::new(0));
        let clicks = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, cx| Host {
            normal: cx.new(|_| CachedAction {
                renders: renders.clone(),
                clicks: clicks.clone(),
                label: "Cached action",
            }),
            deferred: cx.new(|_| CachedPointer {
                renders: renders.clone(),
                clicks: clicks.clone(),
            }),
        });
        cx.update(|window, _| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let previous_renders = renders.get();
            window.draw(cx).clear(cx);
            assert_eq!(
                renders.get(),
                previous_renders,
                "the cached child is reused"
            );
            let tree: serde_json::Value =
                serde_json::from_str(&window.debug_a11y_tree_json().expect("active AX tree"))
                    .unwrap();
            for label in ["Cached action", "Deferred cached action"] {
                let node = tree["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .find(|node| node["aria"]["label"] == label)
                    .expect("reusing a cached subtree retains its accessibility node");
                let id = accesskit::NodeId(node["accesskit_id"].as_str().unwrap().parse().unwrap());
                assert!(window.a11y.node_bounds.contains_key(&id));
                window.simulate_a11y_action(
                    accesskit::ActionRequest {
                        action: accesskit::Action::Click,
                        target_tree: accesskit::TreeId::ROOT,
                        target_node: id,
                        data: None,
                    },
                    cx,
                );
            }
            assert_eq!(
                clicks.get(),
                2,
                "normal and deferred cached actions remain registered"
            );
        });
    }

    #[gpui::test]
    fn accessibility_activation_uses_registered_callback_and_refreshes_the_live_tree(
        cx: &mut TestAppContext,
    ) {
        struct ActivationView {
            renders: Rc<Cell<usize>>,
        }
        impl Render for ActivationView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                div()
                    .id("activation-probe")
                    .role(accesskit::Role::Button)
                    .aria_label("Activation probe")
                    .child("Ready")
            }
        }
        let renders = Rc::new(Cell::new(0));
        let window: AnyWindowHandle = cx
            .open_window(size(px(100.), px(100.)), |_, _| ActivationView {
                renders: renders.clone(),
            })
            .into();
        cx.run_until_parked();
        window
            .update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
                assert!(!window.is_a11y_active());
                assert!(window.debug_a11y_tree_json().is_none());
                assert!(!window.invalidator.is_dirty());
                let initial = window
                    .simulate_a11y_activation()
                    .expect("the test platform keeps its registered activation callback")
                    .expect("the platform activation callback returns its initial tree");
                assert_eq!(initial.nodes.len(), 1);
                assert_eq!(initial.nodes[0].1.role(), accesskit::Role::Window);
                assert!(
                    !window.invalidator.is_dirty(),
                    "refresh is delivered through the asynchronous activation channel"
                );
            })
            .unwrap();

        let renders_before_activation = renders.get();
        cx.run_until_parked();
        window
            .update(cx, |_, window, _| {
                // Test-mode effect flushing draws the dirty window immediately.
                assert!(
                    renders.get() > renders_before_activation,
                    "the registered platform activation receiver refreshed and redrew the window"
                );
                assert!(window.is_a11y_active());
                let tree: serde_json::Value =
                    serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                assert!(tree["nodes"].as_object().unwrap().values().any(|node| {
                    node["aria"]["role"] == "Button" && node["aria"]["label"] == "Activation probe"
                }));
            })
            .unwrap();
    }

    #[gpui::test]
    fn accessibility_activation_rejects_force_disabled_windows(cx: &mut TestAppContext) {
        cx.disable_accessibility();
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            let error = window
                .simulate_a11y_activation()
                .expect_err("forced-off windows have no adapter callbacks");
            assert!(error.to_string().contains("callbacks are not initialized"));
            window.draw(cx).clear(cx);
            assert!(!window.is_a11y_active());
            assert!(window.debug_a11y_tree_json().is_none());
        });
    }
    struct AxOwnerRoot;
    struct AxOtherRoot;
    struct AxOwnerScope {
        owner: SharedString,
        child: AnyElement,
    }
    impl IntoElement for AxOwnerScope {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for AxOwnerScope {
        type RequestLayoutState = ();
        type PrepaintState = ();
        fn id(&self) -> Option<ElementId> {
            None
        }
        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }
        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&crate::InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, ()) {
            (
                window.with_a11y_owner::<AxOwnerRoot, _>(self.owner.clone(), |window| {
                    self.child.request_layout(window, cx)
                }),
                (),
            )
        }
        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&crate::InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            window.with_a11y_owner::<AxOwnerRoot, _>(self.owner.clone(), |window| {
                self.child.prepaint(window, cx)
            });
        }
        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&crate::InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            window.with_a11y_owner::<AxOwnerRoot, _>(self.owner.clone(), |window| {
                self.child.paint(window, cx)
            });
        }
    }
    #[gpui::test]
    fn ax_owner_scope_follows_cached_deferred_views_without_invalidating_stable_owners(
        cx: &mut TestAppContext,
    ) {
        struct Part {
            renders: usize,
            phases: Rc<RefCell<Vec<SharedString>>>,
        }
        impl Render for Part {
            fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders += 1;
                let owner = window
                    .a11y_owner::<AxOwnerRoot>()
                    .expect("explicit AX owner")
                    .clone();
                let before = self.phases.clone();
                let after = self.phases.clone();
                div()
                    .id("owned-name")
                    .role(crate::Role::Heading)
                    .accessibility_id(format!("{owner}-name"))
                    .accessibility_name_for(owner)
                    .aria_label("Owned name")
                    .w(px(80.))
                    .h(px(30.))
                    .child(
                        canvas(
                            move |_, window, _| {
                                before.borrow_mut().push(
                                    window
                                        .a11y_owner::<AxOwnerRoot>()
                                        .expect("prepaint AX owner")
                                        .clone(),
                                );
                            },
                            move |_, _, window, _| {
                                after.borrow_mut().push(
                                    window
                                        .a11y_owner::<AxOwnerRoot>()
                                        .expect("paint AX owner")
                                        .clone(),
                                );
                            },
                        )
                        .w(px(80.))
                        .h(px(30.)),
                    )
            }
        }
        struct Unrelated {
            renders: usize,
        }
        impl Render for Unrelated {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders += 1;
                div().w(px(10.)).h(px(10.))
            }
        }
        struct Probe {
            owner: SharedString,
            part: Entity<Part>,
            unrelated: Entity<Unrelated>,
        }
        impl Render for Probe {
            fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                assert!(
                    window.a11y_owner::<AxOwnerRoot>().is_none(),
                    "AX scope cannot leak into a sibling"
                );
                AxOwnerScope {
                    owner: self.owner.clone(),
                    child: div()
                        .id("owned-dialog")
                        .role(crate::Role::Dialog)
                        .accessibility_id(self.owner.clone())
                        .w(px(160.))
                        .h(px(80.))
                        .child(deferred(self.part.clone().cached(
                            crate::StyleRefinement::default().w(px(80.)).h(px(30.)),
                        )))
                        .child(
                            self.unrelated
                                .clone()
                                .cached(crate::StyleRefinement::default().w(px(10.)).h(px(10.))),
                        )
                        .into_any_element(),
                }
            }
        }
        let phases = Rc::new(RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view(|_, cx| Probe {
            owner: "first-owner".into(),
            part: cx.new(|_| Part {
                renders: 0,
                phases: phases.clone(),
            }),
            unrelated: cx.new(|_| Unrelated { renders: 0 }),
        });
        cx.update(|window, _| {
            assert!(window.a11y_owner::<AxOwnerRoot>().is_none());
            window.with_a11y_owner::<AxOwnerRoot, _>("outer".into(), |window| {
                window.with_a11y_owner::<AxOtherRoot, _>("different-root".into(), |window| {
                    assert_eq!(
                        window.a11y_owner::<AxOwnerRoot>().unwrap().as_ref(),
                        "outer"
                    );
                    window.with_a11y_owner::<AxOwnerRoot, _>("inner".into(), |window| {
                        assert_eq!(
                            window.a11y_owner::<AxOwnerRoot>().unwrap().as_ref(),
                            "inner"
                        );
                    });
                    assert_eq!(
                        window.a11y_owner::<AxOwnerRoot>().unwrap().as_ref(),
                        "outer"
                    );
                });
                assert!(window.a11y_owner::<AxOtherRoot>().is_none());
            });
            assert!(window.a11y_owner::<AxOwnerRoot>().is_none());
            window.simulate_a11y_activation().unwrap();
        });
        cx.run_until_parked();
        let assert_named = |cx: &mut crate::VisualTestContext| {
            cx.update(|window, _| {
                let tree: serde_json::Value =
                    serde_json::from_str(&window.debug_a11y_tree_json().expect("active AX tree"))
                        .unwrap();
                let nodes = tree["nodes"].as_object().unwrap();
                let owner = nodes
                    .values()
                    .find(|node| node["aria"]["role"] == "Dialog")
                    .expect("live owner");
                let part = nodes
                    .values()
                    .find(|node| node["aria"]["label"] == "Owned name")
                    .expect("late deferred part");
                assert_eq!(
                    owner["aria"]["labelled_by"],
                    serde_json::json!([part["accesskit_id"]])
                );
                assert!(window.a11y_owner::<AxOwnerRoot>().is_none());
            });
        };
        assert_named(cx);
        assert!(phases.borrow().len() >= 2);
        assert!(
            phases
                .borrow()
                .iter()
                .all(|owner| owner.as_ref() == "first-owner")
        );
        let initial = view.read_with(cx, |view, cx| {
            (view.part.read(cx).renders, view.unrelated.read(cx).renders)
        });
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_named(cx);
        assert_eq!(
            view.read_with(cx, |view, cx| (
                view.part.read(cx).renders,
                view.unrelated.read(cx).renders
            )),
            initial,
            "AX ownership identity does not change on an unrelated parent render"
        );
        phases.borrow_mut().clear();
        view.update(cx, |view, cx| {
            view.owner = "second-owner".into();
            cx.notify();
        });
        cx.run_until_parked();
        assert_named(cx);
        assert!(view.read_with(cx, |view, cx| view.part.read(cx).renders) > initial.0);
        assert!(phases.borrow().len() >= 2);
        assert!(
            phases
                .borrow()
                .iter()
                .all(|owner| owner.as_ref() == "second-owner")
        );
    }
}

#[cfg(test)]
mod key_text_action_tests {
    use super::*;
    use crate::{Context, Render, TestAppContext, div};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    #[derive(Clone, Debug, PartialEq, crate::Action)]
    #[action(no_json, no_register)]
    struct TextAction(String);
    crate::actions!(key_text_fixture, [Ancestor, Local]);

    fn map_text(text: &str) -> Option<TextAction> {
        (text != "?" && text != " ").then(|| TextAction(text.to_owned()))
    }

    #[derive(Clone)]
    struct NativeTextHandler(Rc<RefCell<String>>);
    impl InputHandler for NativeTextHandler {
        fn selected_text_range(
            &mut self,
            _: bool,
            _: &mut Window,
            _: &mut App,
        ) -> Option<crate::UTF16Selection> {
            None
        }
        fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> {
            None
        }
        fn text_for_range(
            &mut self,
            _: Range<usize>,
            _: &mut Option<Range<usize>>,
            _: &mut Window,
            _: &mut App,
        ) -> Option<String> {
            None
        }
        fn replace_text_in_range(
            &mut self,
            _: Option<Range<usize>>,
            text: &str,
            _: &mut Window,
            _: &mut App,
        ) {
            self.0.borrow_mut().push_str(text);
        }
        fn replace_and_mark_text_in_range(
            &mut self,
            _: Option<Range<usize>>,
            text: &str,
            _: Option<Range<usize>>,
            _: &mut Window,
            _: &mut App,
        ) {
            self.0.borrow_mut().push_str(text);
        }
        fn unmark_text(&mut self, _: &mut Window, _: &mut App) {}
        fn bounds_for_range(
            &mut self,
            _: Range<usize>,
            _: &mut Window,
            _: &mut App,
        ) -> Option<Bounds<Pixels>> {
            None
        }
        fn character_index_for_point(
            &mut self,
            _: Point<Pixels>,
            _: &mut Window,
            _: &mut App,
        ) -> Option<usize> {
            None
        }
    }

    struct TextOwner {
        focus: FocusHandle,
        events: Rc<RefCell<Vec<String>>>,
        child_focus: FocusHandle,
        visible: bool,
        on_local: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
        on_text: Option<fn(&mut App)>,
        mapper: Option<fn(&str) -> Option<TextAction>>,
        renders: Rc<Cell<usize>>,
        native_input: Option<NativeTextHandler>,
    }
    impl TextOwner {
        fn new(cx: &mut App) -> Self {
            Self {
                focus: cx.focus_handle(),
                events: Rc::default(),
                child_focus: cx.focus_handle(),
                visible: true,
                on_local: None,
                on_text: None,
                mapper: Some(map_text),
                renders: Rc::default(),
                native_input: None,
            }
        }
    }
    impl Render for TextOwner {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let text = self.events.clone();
            let on_text = self.on_text;
            let native_input = self.native_input.clone();
            let native_focus = self.focus.clone();
            let ancestor = self.events.clone();
            let local = self.events.clone();
            let on_local = self.on_local.clone();
            if !self.visible {
                return div().into_any_element();
            }
            div()
                .key_context("TextAncestor")
                .on_action(move |_: &Ancestor, _, _| ancestor.borrow_mut().push("ancestor".into()))
                .child(
                    div()
                        .id("text-owner")
                        .track_focus(&self.focus)
                        .key_context("TextOwner")
                        .when_some(self.mapper, |element, map| element.key_text_action(map))
                        .on_action(move |action: &TextAction, _, cx| {
                            text.borrow_mut().push(action.0.clone());
                            if let Some(handler) = on_text {
                                handler(cx);
                            }
                        })
                        .on_action(move |_: &Local, window, cx| {
                            local.borrow_mut().push("local".into());
                            if let Some(handler) = &on_local {
                                handler(window, cx);
                            }
                        })
                        .size(px(100.))
                        .child(
                            crate::canvas(
                                |_, _, _| (),
                                move |_, _, window, cx| {
                                    if let Some(handler) = native_input {
                                        window.handle_input(&native_focus, handler, cx);
                                    }
                                },
                            )
                            .size(px(1.)),
                        )
                        .child(
                            div()
                                .id("unmapped-child")
                                .track_focus(&self.child_focus)
                                .key_context("UnmappedChild")
                                .size(px(10.)),
                        ),
                )
                .into_any_element()
        }
    }

    #[gpui::test]
    fn key_text_actions_own_text_ahead_of_ancestor_and_global_bindings(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                crate::KeyBinding::new("f", Ancestor, Some("TextAncestor")),
                crate::KeyBinding::new("富", Ancestor, None),
                crate::KeyBinding::new("é", Ancestor, Some("TextAncestor")),
            ])
        });
        let (view, cx) = cx.add_window_view(|_, cx| TextOwner::new(cx));
        cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus.clone();
            focus.focus(window, cx);
        });
        for key in ["f", "富", "é"] {
            cx.simulate_keystrokes(key);
        }
        assert_eq!(
            view.read_with(cx, |view, _| view.events.borrow().clone()),
            ["f", "富", "é"]
        );
    }

    #[gpui::test]
    fn key_text_action_does_not_reach_a_moved_or_removed_owner(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys([crate::KeyBinding::new("f", Local, Some("TextOwner"))]));
        #[derive(Clone, Copy, Debug)]
        enum Change {
            Focus,
            Remove,
            Unregister,
            Refresh,
        }
        for change in [
            Change::Focus,
            Change::Remove,
            Change::Unregister,
            Change::Refresh,
        ] {
            let (view, cx) = cx.add_window_view(|_, cx| TextOwner::new(cx));
            let weak = view.downgrade();
            let child = view.read_with(cx, |view, _| view.child_focus.clone());
            view.update(cx, |view, cx| {
                view.on_local = Some(Rc::new(move |window, cx| {
                    match change {
                        Change::Focus => child.focus(window, cx),
                        Change::Remove | Change::Unregister | Change::Refresh => {
                            weak.update(cx, |view, cx| {
                                match change {
                                    Change::Remove => view.visible = false,
                                    Change::Unregister => view.mapper = None,
                                    _ => {}
                                }
                                cx.notify();
                            })
                            .unwrap();
                        }
                    }
                    cx.propagate();
                }));
                cx.notify();
            });
            cx.update(|window, cx| {
                window.activate_window();
                let focus = view.read(cx).focus.clone();
                focus.focus(window, cx);
            });
            cx.simulate_keystrokes("f");
            let expected = if matches!(change, Change::Refresh) {
                vec!["local", "f"]
            } else {
                vec!["local"]
            };
            assert_eq!(
                view.read_with(cx, |view, _| view.events.borrow().clone()),
                expected,
                "{change:?}"
            );
        }
    }

    #[gpui::test]
    fn key_text_actions_replay_failed_and_expired_chords_once(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys([crate::KeyBinding::new("f g", Local, Some("TextOwner"))]));
        let mut failures = Vec::new();
        for sequence in ["f z", "f"] {
            let (view, cx) = cx.add_window_view(|_, cx| TextOwner::new(cx));
            cx.update(|window, cx| {
                window.activate_window();
                let focus = view.read(cx).focus.clone();
                focus.focus(window, cx);
            });
            cx.simulate_keystrokes(sequence);
            if sequence == "f" {
                cx.executor().advance_clock(crate::PENDING_INPUT_TIMEOUT);
                cx.run_until_parked();
            }
            let expected = if sequence == "f" {
                vec!["f"]
            } else {
                vec!["f", "z"]
            };
            let actual = view.read_with(cx, |view, _| view.events.borrow().clone());
            if actual != expected {
                failures.push(format!("{sequence:?}: {actual:?} != {expected:?}"));
            }
            if cx.update(|window, _| window.has_pending_keystrokes()) {
                failures.push(format!("{sequence:?}: pending input was not released"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[gpui::test]
    fn key_text_actions_leave_unregistered_interceptor_dispatch_unchanged(cx: &mut TestAppContext) {
        struct PlainTargets {
            before: FocusHandle,
            after: FocusHandle,
            events: Rc<RefCell<Vec<&'static str>>>,
        }
        impl Render for PlainTargets {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let before = self.events.clone();
                let after = self.events.clone();
                div()
                    .child(
                        div()
                            .id("before")
                            .track_focus(&self.before)
                            .key_context("PlainBefore")
                            .on_action(move |_: &Local, _, _| before.borrow_mut().push("before")),
                    )
                    .child(
                        div()
                            .id("after")
                            .track_focus(&self.after)
                            .key_context("PlainAfter")
                            .on_action(move |_: &Local, _, _| after.borrow_mut().push("after")),
                    )
            }
        }
        cx.update(|cx| {
            cx.bind_keys([
                crate::KeyBinding::new("f", Local, Some("PlainBefore")),
                crate::KeyBinding::new("f", Local, Some("PlainAfter")),
            ])
        });
        let (view, cx) = cx.add_window_view(|_, cx| PlainTargets {
            before: cx.focus_handle(),
            after: cx.focus_handle(),
            events: Rc::default(),
        });
        let after = view.read_with(cx, |view, _| view.after.clone());
        let _subscription = cx.update(|window, cx| {
            window.activate_window();
            let before = view.read(cx).before.clone();
            before.focus(window, cx);
            cx.intercept_keystrokes(move |_, window, cx| {
                after.focus(window, cx);
                window.refresh();
            })
        });
        cx.simulate_keystrokes("f");
        assert_eq!(
            view.read_with(cx, |view, _| view.events.borrow().clone()),
            ["before"]
        );
    }

    #[gpui::test]
    fn key_text_actions_preserve_focused_bindings_chords_and_suppression(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("f", Local, Some("TextOwner")),
                KeyBinding::new("f", Ancestor, Some("TextOwner")),
                KeyBinding::new("g j", Local, Some("TextOwner")),
                KeyBinding::new("g", Ancestor, None),
                KeyBinding::new("q", Local, Some("TextOwner")),
                KeyBinding::new("q", crate::NoAction, Some("TextOwner")),
                KeyBinding::new("w", Local, Some("TextOwner")),
                KeyBinding::new("w", crate::Unbind(Local.name().into()), Some("TextOwner")),
                KeyBinding::new("z z", Ancestor, Some("TextAncestor")),
                KeyBinding::new("ctrl-k j", Ancestor, Some("TextAncestor")),
            ])
        });
        let (view, cx) = cx.add_window_view(|_, cx| TextOwner::new(cx));
        cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus.clone();
            focus.focus(window, cx);
        });
        for (sequence, expected) in [
            ("f", "ancestor"),
            ("g j", "local"),
            ("q", "q"),
            ("w", "w"),
            ("z", "z"),
            ("ctrl-k j", "ancestor"),
        ] {
            view.read_with(cx, |view, _| view.events.borrow_mut().clear());
            cx.simulate_keystrokes(sequence);
            assert_eq!(
                view.read_with(cx, |view, _| view.events.borrow().clone()),
                [expected],
                "{sequence}"
            );
            cx.update(|window, _| assert!(!window.has_pending_keystrokes()));
        }
        cx.simulate_keystrokes("g");
        let pause_owner = cx.update(|_, cx| cx.new(|_| ()));
        cx.update(|window, cx| {
            assert!(window.set_pending_input_timeout_paused(&pause_owner, true, cx))
        });
        cx.executor()
            .advance_clock(crate::PENDING_INPUT_TIMEOUT * 2);
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, _| view.events.borrow().clone()),
            ["ancestor"]
        );
        cx.update(|window, cx| {
            assert!(window.set_pending_input_timeout_paused(&pause_owner, false, cx))
        });
        cx.executor().advance_clock(crate::PENDING_INPUT_TIMEOUT);
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, _| view.events.borrow().clone()),
            ["ancestor", "g"]
        );
    }

    #[gpui::test]
    fn key_text_actions_preserve_rejection_propagation_modifiers_and_single_observation(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("x", Ancestor, Some("TextAncestor")),
                KeyBinding::new("?", Ancestor, Some("TextAncestor")),
                KeyBinding::new("ctrl-f", Ancestor, Some("TextAncestor")),
                KeyBinding::new("alt-f", Ancestor, Some("TextAncestor")),
                KeyBinding::new("cmd-f", Ancestor, Some("TextAncestor")),
                KeyBinding::new("shift-f", Ancestor, None),
            ])
        });
        let (view, cx) = cx.add_window_view(|_, cx| TextOwner::new(cx));
        let observations = Rc::new(RefCell::new(Vec::new()));
        let observed = observations.clone();
        let _subscription = cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus.clone();
            focus.focus(window, cx);
            cx.observe_keystrokes(move |event, _, _| {
                observed
                    .borrow_mut()
                    .push(event.action.as_ref().map(|action| action.name().to_owned()))
            })
        });
        cx.simulate_keystrokes("a");
        assert_eq!(
            view.read_with(cx, |view, _| view.events.borrow().clone()),
            ["a"]
        );
        assert_eq!(observations.borrow().len(), 1);
        assert_eq!(
            observations.borrow()[0].as_deref(),
            Some(TextAction("a".into()).name())
        );
        view.update(cx, |view, cx| {
            view.on_text = Some(|cx| cx.propagate());
            cx.notify();
        });
        observations.borrow_mut().clear();
        cx.simulate_keystrokes("x");
        assert_eq!(
            view.read_with(cx, |view, _| view.events.borrow().clone()),
            ["a", "x", "ancestor"]
        );
        assert_eq!(
            observations.borrow().as_slice(),
            [Some(Ancestor.name().to_owned())]
        );
        view.update(cx, |view, cx| {
            view.on_text = None;
            cx.notify();
        });
        for sequence in ["?", "ctrl-f", "alt-f", "cmd-f"] {
            cx.simulate_keystrokes(sequence);
        }
        let mut keystroke = Keystroke::parse("shift-f").unwrap();
        keystroke.key_char = Some("F".into());
        cx.simulate_event(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        });
        assert_eq!(
            view.read_with(cx, |view, _| view.events.borrow().clone()),
            [
                "a", "x", "ancestor", "ancestor", "ancestor", "ancestor", "ancestor", "F"
            ]
        );
    }

    #[gpui::test]
    fn key_text_actions_leave_character_input_and_unmapped_children_to_their_handlers(
        cx: &mut TestAppContext,
    ) {
        let committed = Rc::new(RefCell::new(String::new()));
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = TextOwner::new(cx);
            view.native_input = Some(NativeTextHandler(committed.clone()));
            view
        });
        cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus.clone();
            focus.focus(window, cx);
            window.draw(cx).clear(cx);
        });
        let mut keystroke = Keystroke::parse("f").unwrap();
        keystroke.key_char = Some("f".into());
        cx.update(|window, cx| {
            let result = window.dispatch_event(
                PlatformInput::KeyDown(KeyDownEvent {
                    keystroke,
                    is_held: false,
                    prefer_character_input: true,
                }),
                cx,
            );
            assert!(result.propagate);
            let mut handler = window
                .platform_window
                .take_input_handler()
                .expect("native handler");
            handler.dispatch_input("富", window, cx);
            window.platform_window.set_input_handler(handler);
        });
        assert_eq!(committed.borrow().as_str(), "富");
        assert!(view.read_with(cx, |view, _| view.events.borrow().is_empty()));
        cx.update(|window, cx| {
            let child = view.read(cx).child_focus.clone();
            child.focus(window, cx);
        });
        cx.simulate_keystrokes("f");
        assert!(
            view.read_with(cx, |view, _| view.events.borrow().is_empty()),
            "an unmapped child must not inherit its parent's mapper"
        );
    }

    #[gpui::test]
    fn key_text_actions_follow_cached_and_deferred_dispatch_reuse_and_cleanup(
        cx: &mut TestAppContext,
    ) {
        struct Host {
            owner: Entity<TextOwner>,
            deferred: bool,
            visible: bool,
        }
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                if !self.visible {
                    return div().into_any_element();
                }
                let owner = self
                    .owner
                    .clone()
                    .cached(crate::StyleRefinement::default().w(px(100.)).h(px(100.)));
                if self.deferred {
                    crate::deferred(owner).into_any_element()
                } else {
                    owner.into_any_element()
                }
            }
        }
        for deferred in [false, true] {
            let (host, cx) = cx.add_window_view(|_, cx| Host {
                owner: cx.new(|cx| TextOwner::new(cx)),
                deferred,
                visible: true,
            });
            let owner = host.read_with(cx, |host, _| host.owner.clone());
            cx.update(|window, cx| {
                window.activate_window();
                let focus = owner.read(cx).focus.clone();
                focus.focus(window, cx);
            });
            cx.simulate_keystrokes("f");
            let renders = owner.read_with(cx, |owner, _| owner.renders.get());
            host.update(cx, |_, cx| cx.notify());
            cx.simulate_keystrokes("é");
            assert_eq!(
                owner.read_with(cx, |owner, _| owner.renders.get()),
                renders,
                "cached {deferred}"
            );
            assert_eq!(
                owner.read_with(cx, |owner, _| owner.events.borrow().clone()),
                ["f", "é"]
            );
            host.update(cx, |host, cx| {
                host.visible = false;
                cx.notify();
            });
            cx.simulate_keystrokes("f");
            assert_eq!(
                owner.read_with(cx, |owner, _| owner.events.borrow().clone()),
                ["f", "é"],
                "removed owner must not receive text"
            );
        }
    }

    #[gpui::test]
    fn key_text_actions_preserve_completed_prefix_bindings_during_replay(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("f g", Local, Some("TextOwner")),
                KeyBinding::new("f g h", Ancestor, Some("TextOwner")),
            ])
        });
        let mut failures = Vec::new();
        for sequence in ["f g", "f g z"] {
            let (view, cx) = cx.add_window_view(|_, cx| TextOwner::new(cx));
            cx.update(|window, cx| {
                window.activate_window();
                let focus = view.read(cx).focus.clone();
                focus.focus(window, cx);
            });
            cx.simulate_keystrokes(sequence);
            if sequence == "f g" {
                cx.executor().advance_clock(crate::PENDING_INPUT_TIMEOUT);
                cx.run_until_parked();
            }
            let expected = if sequence == "f g" {
                vec!["local"]
            } else {
                vec!["local", "z"]
            };
            let actual = view.read_with(cx, |view, _| view.events.borrow().clone());
            if actual != expected {
                failures.push(format!("{sequence:?}: {actual:?} != {expected:?}"));
            }
            if cx.update(|window, _| window.has_pending_keystrokes()) {
                failures.push(format!("{sequence:?}: still pending"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    crate::actions!(
        window_scope_fixture,
        [WindowScopeDismiss, WindowScopeLocal, WindowScopeAncestor]
    );
    struct WindowScopeOwner {
        enabled: bool,
        inert: bool,
        propagate: bool,
        events: Rc<RefCell<Vec<&'static str>>>,
        renders: Rc<Cell<usize>>,
    }
    impl Render for WindowScopeOwner {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let enabled = self.enabled;
            let inert = self.inert;
            let propagate = self.propagate;
            let events = self.events.clone();
            div().id("scope-declaration").child(
                crate::canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| {
                        let declare = |window: &mut Window| {
                            if enabled {
                                window.on_window_action(
                                    "WindowEscapeScope",
                                    move |_: &WindowScopeDismiss, _, cx| {
                                        events.borrow_mut().push("window");
                                        if propagate {
                                            cx.propagate();
                                        }
                                    },
                                );
                            }
                        };
                        if inert {
                            window.with_inert_content(declare);
                        } else {
                            declare(window);
                        }
                        let _ = cx;
                    },
                )
                .size(px(1.)),
            )
        }
    }
    struct WindowScopeHost {
        focus: FocusHandle,
        owner: crate::Entity<WindowScopeOwner>,
        events: Rc<RefCell<Vec<&'static str>>>,
        focused_binding: bool,
        ancestor_binding: bool,
        propagate: bool,
        visible: bool,
        deferred: bool,
    }
    impl WindowScopeHost {
        fn new(cx: &mut Context<Self>) -> Self {
            let events = Rc::new(RefCell::new(Vec::new()));
            let owner_events = events.clone();
            Self {
                focus: cx.focus_handle(),
                owner: cx.new(|_| WindowScopeOwner {
                    enabled: true,
                    inert: false,
                    propagate: false,
                    events: owner_events,
                    renders: Rc::new(Cell::new(0)),
                }),
                events,
                focused_binding: false,
                ancestor_binding: false,
                propagate: false,
                visible: true,
                deferred: false,
            }
        }
    }
    impl Render for WindowScopeHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let local = self.events.clone();
            let ancestor = self.events.clone();
            let propagate = self.propagate;
            let mut root = div()
                .key_context(if self.ancestor_binding {
                    "WindowScopeAncestor"
                } else {
                    "WindowScopeHost"
                })
                .on_action(move |_: &WindowScopeAncestor, _, cx| {
                    ancestor.borrow_mut().push("ancestor");
                    if propagate {
                        cx.propagate();
                    }
                })
                .child(
                    div()
                        .id("focused-sibling")
                        .size(px(20.))
                        .track_focus(&self.focus)
                        .key_context(if self.focused_binding {
                            "WindowScopeFocused"
                        } else {
                            "WindowScopeFocus"
                        })
                        .on_action(move |_: &WindowScopeLocal, _, cx| {
                            local.borrow_mut().push("local");
                            if propagate {
                                cx.propagate();
                            }
                        }),
                );
            if self.visible {
                let owner = self
                    .owner
                    .clone()
                    .cached(crate::StyleRefinement::default().size(px(1.)));
                root = root.child(if self.deferred {
                    crate::deferred(owner).into_any_element()
                } else {
                    owner.into_any_element()
                });
            }
            root
        }
    }
    fn draw_window_scope(cx: &mut crate::VisualTestContext) {
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    fn focus_window_scope(
        host: &crate::Entity<WindowScopeHost>,
        cx: &mut crate::VisualTestContext,
    ) {
        cx.update(|w, cx| {
            w.activate_window();
            host.read(cx).focus.clone().focus(w, cx);
        });
        draw_window_scope(cx);
    }
    #[gpui::test]
    fn window_actions_follow_focused_ancestor_and_global_propagation(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("escape", WindowScopeLocal, Some("WindowScopeFocused")),
                KeyBinding::new("escape", WindowScopeAncestor, Some("WindowScopeAncestor")),
                KeyBinding::new("escape", WindowScopeDismiss, Some("WindowEscapeScope")),
            ])
        });
        let (host, cx) = cx.add_window_view(|_, cx| WindowScopeHost::new(cx));
        let events = host.read_with(cx, |h, _| h.events.clone());
        let owner = host.read_with(cx, |h, _| h.owner.clone());
        let global = events.clone();
        cx.update(|_, cx| {
            cx.on_action(move |_: &WindowScopeDismiss, _| global.borrow_mut().push("global"));
        });
        host.update(cx, |h, cx| {
            h.focused_binding = true;
            h.ancestor_binding = true;
            cx.notify();
        });
        focus_window_scope(&host, cx);
        cx.simulate_keystrokes("escape");
        assert_eq!(*events.borrow(), ["local"]);
        events.borrow_mut().clear();
        host.update(cx, |h, cx| {
            h.focused_binding = false;
            cx.notify();
        });
        cx.simulate_keystrokes("escape");
        assert_eq!(*events.borrow(), ["ancestor"]);
        events.borrow_mut().clear();
        host.update(cx, |h, cx| {
            h.focused_binding = true;
            h.propagate = true;
            cx.notify();
        });
        cx.simulate_keystrokes("escape");
        assert_eq!(*events.borrow(), ["local", "ancestor", "window"]);
        events.borrow_mut().clear();
        owner.update(cx, |o, cx| {
            o.propagate = true;
            cx.notify();
        });
        cx.simulate_keystrokes("escape");
        assert_eq!(*events.borrow(), ["local", "ancestor", "window", "global"]);
        events.borrow_mut().clear();
        cx.update(|w, cx| {
            host.read(cx)
                .focus
                .clone()
                .dispatch_action(&WindowScopeDismiss, w, cx)
        });
        assert_eq!(
            *events.borrow(),
            ["window", "global"],
            "a window listener is bubble-only and invoked once"
        );
    }
    struct ActionInvocationHost {
        focus: FocusHandle,
        events: Rc<RefCell<Vec<(&'static str, Option<ActionInvocation>)>>>,
    }
    impl ActionInvocationHost {
        fn new(cx: &mut Context<Self>) -> Self {
            Self {
                focus: cx.focus_handle(),
                events: Rc::new(RefCell::new(Vec::new())),
            }
        }
    }
    impl Render for ActionInvocationHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let outer = self.events.clone();
            let inner = self.events.clone();
            let focus = self.focus.clone();
            div()
                .track_focus(&self.focus)
                .key_context("ActionInvocationTest")
                .on_action(move |_: &WindowScopeLocal, window, cx| {
                    outer
                        .borrow_mut()
                        .push(("outer", window.action_invocation()));
                    focus.dispatch_action(&WindowScopeAncestor, window, cx);
                    outer
                        .borrow_mut()
                        .push(("restored", window.action_invocation()));
                })
                .on_action(move |_: &WindowScopeAncestor, window, _| {
                    inner
                        .borrow_mut()
                        .push(("nested", window.action_invocation()));
                })
        }
    }
    fn focus_action_invocation(
        host: &crate::Entity<ActionInvocationHost>,
        cx: &mut crate::VisualTestContext,
    ) {
        cx.update(|window, cx| {
            window.activate_window();
            host.read(cx).focus.clone().focus(window, cx);
            assert_eq!(window.action_invocation(), None);
        });
        draw_window_scope(cx);
    }
    fn invocation_key(cx: &mut crate::VisualTestContext, key: &str, is_held: bool) {
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held,
            prefer_character_input: false,
        });
        cx.update(|window, _| assert_eq!(window.action_invocation(), None));
    }

    #[gpui::test]
    fn action_invocation_distinguishes_keys_and_restores_nested_programmatic_dispatch(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys([KeyBinding::new(
                "ctrl-k",
                WindowScopeLocal,
                Some("ActionInvocationTest"),
            )])
        });
        let (host, cx) = cx.add_window_view(|_, cx| ActionInvocationHost::new(cx));
        focus_action_invocation(&host, cx);
        let events = host.read_with(cx, |host, _| host.events.clone());
        invocation_key(cx, "ctrl-k", false);
        invocation_key(cx, "ctrl-k", true);
        assert_eq!(
            *events.borrow(),
            [
                ("outer", Some(ActionInvocation::KeyPress)),
                ("nested", Some(ActionInvocation::Programmatic)),
                ("restored", Some(ActionInvocation::KeyPress)),
                ("outer", Some(ActionInvocation::KeyRepeat)),
                ("nested", Some(ActionInvocation::Programmatic)),
                ("restored", Some(ActionInvocation::KeyRepeat)),
            ]
        );
        events.borrow_mut().clear();
        cx.simulate_event(crate::KeyUpEvent {
            keystroke: Keystroke::parse("ctrl-k").unwrap(),
        });
        assert!(events.borrow().is_empty());
        cx.update(|window, cx| {
            host.read(cx)
                .focus
                .clone()
                .dispatch_action(&WindowScopeLocal, window, cx)
        });
        assert_eq!(
            *events.borrow(),
            [
                ("outer", Some(ActionInvocation::Programmatic)),
                ("nested", Some(ActionInvocation::Programmatic)),
                ("restored", Some(ActionInvocation::Programmatic)),
            ]
        );
        cx.update(|window, _| assert_eq!(window.action_invocation(), None));
    }

    #[gpui::test]
    fn action_invocation_preserves_held_metadata_for_pending_timeout_and_unmatched_suffix(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("ctrl-k", WindowScopeLocal, Some("ActionInvocationTest")),
                KeyBinding::new(
                    "ctrl-k ctrl-x",
                    WindowScopeAncestor,
                    Some("ActionInvocationTest"),
                ),
            ])
        });
        let (host, cx) = cx.add_window_view(|_, cx| ActionInvocationHost::new(cx));
        focus_action_invocation(&host, cx);
        let events = host.read_with(cx, |host, _| host.events.clone());
        for is_held in [false, true] {
            invocation_key(cx, "ctrl-k", is_held);
            assert!(cx.update(|window, _| window.has_pending_keystrokes()));
            cx.executor().advance_clock(crate::PENDING_INPUT_TIMEOUT);
            cx.run_until_parked();
        }
        assert_eq!(
            events
                .borrow()
                .iter()
                .filter(|(name, _)| *name == "outer")
                .map(|(_, origin)| *origin)
                .collect::<Vec<_>>(),
            [
                Some(ActionInvocation::KeyPress),
                Some(ActionInvocation::KeyRepeat)
            ]
        );
        events.borrow_mut().clear();
        invocation_key(cx, "ctrl-k", true);
        invocation_key(cx, "ctrl-z", false);
        assert_eq!(
            events.borrow()[0],
            ("outer", Some(ActionInvocation::KeyRepeat))
        );
        cx.update(|window, _| assert_eq!(window.action_invocation(), None));
    }

    #[gpui::test]
    fn action_invocation_preserves_completing_key_for_chord_and_delayed_chord(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys([KeyBinding::new(
                "ctrl-k ctrl-x",
                WindowScopeLocal,
                Some("ActionInvocationTest"),
            )])
        });
        let (host, cx) = cx.add_window_view(|_, cx| ActionInvocationHost::new(cx));
        focus_action_invocation(&host, cx);
        let events = host.read_with(cx, |host, _| host.events.clone());
        for is_held in [false, true] {
            invocation_key(cx, "ctrl-k", false);
            invocation_key(cx, "ctrl-x", is_held);
        }
        assert_eq!(
            events
                .borrow()
                .iter()
                .filter(|(name, _)| *name == "outer")
                .map(|(_, origin)| *origin)
                .collect::<Vec<_>>(),
            [
                Some(ActionInvocation::KeyPress),
                Some(ActionInvocation::KeyRepeat)
            ]
        );
        events.borrow_mut().clear();
        cx.update(|_, cx| {
            cx.bind_keys([KeyBinding::new(
                "ctrl-k ctrl-x ctrl-y",
                WindowScopeDismiss,
                Some("ActionInvocationTest"),
            )])
        });
        for is_held in [false, true] {
            invocation_key(cx, "ctrl-k", false);
            invocation_key(cx, "ctrl-x", is_held);
            assert!(cx.update(|window, _| window.has_pending_keystrokes()));
            cx.executor().advance_clock(crate::PENDING_INPUT_TIMEOUT);
            cx.run_until_parked();
        }
        assert_eq!(
            events
                .borrow()
                .iter()
                .filter(|(name, _)| *name == "outer")
                .map(|(_, origin)| *origin)
                .collect::<Vec<_>>(),
            [
                Some(ActionInvocation::KeyPress),
                Some(ActionInvocation::KeyRepeat)
            ]
        );
        cx.update(|window, _| assert_eq!(window.action_invocation(), None));
    }

    #[gpui::test]
    fn window_actions_queries_follow_declarations_and_keymap_suppression(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("escape", WindowScopeDismiss, Some("WindowEscapeScope")),
                KeyBinding::new("ctrl-n", WindowScopeDismiss, Some("WindowEscapeScope")),
                KeyBinding::new("ctrl-n", crate::NoAction, Some("WindowScopeFocus")),
                KeyBinding::new("ctrl-u", WindowScopeDismiss, Some("WindowEscapeScope")),
                KeyBinding::new(
                    "ctrl-u",
                    crate::Unbind(WindowScopeDismiss.name().into()),
                    Some("WindowScopeFocus"),
                ),
                KeyBinding::new(
                    "ctrl-k ctrl-r",
                    WindowScopeDismiss,
                    Some("WindowEscapeScope"),
                ),
            ])
        });
        let (host, cx) = cx.add_window_view(|_, cx| WindowScopeHost::new(cx));
        focus_window_scope(&host, cx);
        cx.update(|w, cx| {
            let focus = &host.read(cx).focus;
            assert!(
                w.context_stack()
                    .iter()
                    .any(|c| c.contains("WindowEscapeScope"))
            );
            assert!(
                w.context_stack()
                    .iter()
                    .any(|c| c.contains("WindowScopeHost")),
                "caller root context is retained"
            );
            assert!(w.is_action_available(&WindowScopeDismiss, cx));
            assert!(w.is_action_available_in(&WindowScopeDismiss, focus));
            assert!(
                w.available_actions(cx)
                    .iter()
                    .any(|a| a.partial_eq(&WindowScopeDismiss))
            );
            let bindings = w.bindings_for_action(&WindowScopeDismiss);
            assert_eq!(
                bindings.len(),
                2,
                "suppressed bindings are hidden, without removing the action listener"
            );
            assert_eq!(
                w.bindings_for_action_in(&WindowScopeDismiss, focus).len(),
                2
            );
            assert!(
                w.highest_precedence_binding_for_action_in(&WindowScopeDismiss, focus)
                    .is_some()
            );
            assert!(
                w.highest_precedence_binding_for_action(&WindowScopeDismiss)
                    .is_some()
            );
            assert_eq!(
                w.possible_bindings_for_input(&[Keystroke::parse("ctrl-k").unwrap()])
                    .len(),
                1
            );
        });
        cx.simulate_keystrokes("ctrl-n ctrl-u");
        assert!(host.read_with(cx, |h, _| h.events.borrow().is_empty()));
        cx.simulate_keystrokes("ctrl-k ctrl-r");
        assert_eq!(
            host.read_with(cx, |h, _| h.events.borrow().clone()),
            ["window"]
        );
        let owner = host.read_with(cx, |h, _| h.owner.clone());
        owner.update(cx, |o, cx| {
            o.enabled = false;
            cx.notify();
        });
        draw_window_scope(cx);
        cx.update(|w, cx| {
            assert!(!w.is_action_available(&WindowScopeDismiss, cx));
            assert!(
                !w.context_stack()
                    .iter()
                    .any(|c| c.contains("WindowEscapeScope"))
            );
            assert!(w.bindings_for_action(&WindowScopeDismiss).is_empty());
            assert!(
                w.possible_bindings_for_input(&[Keystroke::parse("ctrl-k").unwrap()])
                    .is_empty()
            );
        });
        cx.simulate_keystrokes("escape");
        assert_eq!(host.read_with(cx, |h, _| h.events.borrow().len()), 1);
    }
    #[gpui::test]
    fn window_actions_replay_cached_deferred_owners_and_do_not_leak_windows(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys([KeyBinding::new(
                "escape",
                WindowScopeDismiss,
                Some("WindowEscapeScope"),
            )])
        });
        for deferred in [false, true] {
            let (host, cx) = cx.add_window_view(|_, cx| WindowScopeHost::new(cx));
            host.update(cx, |h, cx| {
                h.deferred = deferred;
                cx.notify();
            });
            focus_window_scope(&host, cx);
            let owner = host.read_with(cx, |h, _| h.owner.clone());
            let events = host.read_with(cx, |h, _| h.events.clone());
            cx.simulate_keystrokes("escape");
            let renders = owner.read_with(cx, |o, _| o.renders.get());
            host.update(cx, |_, cx| cx.notify());
            cx.simulate_keystrokes("escape");
            assert_eq!(
                owner.read_with(cx, |o, _| o.renders.get()),
                renders,
                "cached owner must really be replayed"
            );
            assert_eq!(
                *events.borrow(),
                ["window", "window"],
                "reuse registers once per frame"
            );
            owner.update(cx, |o, cx| {
                o.inert = true;
                cx.notify();
            });
            draw_window_scope(cx);
            cx.update(|w, cx| assert!(!w.is_action_available(&WindowScopeDismiss, cx)));
            owner.update(cx, |o, cx| {
                o.inert = false;
                cx.notify();
            });
            draw_window_scope(cx);
            host.update(cx, |h, cx| {
                h.visible = false;
                cx.notify();
            });
            draw_window_scope(cx);
            cx.update(|w, cx| assert!(!w.is_action_available(&WindowScopeDismiss, cx)));
            host.update(cx, |h, cx| {
                h.visible = true;
                cx.notify();
            });
            draw_window_scope(cx);
            let (other, other_cx) = cx.add_window_view(|_, cx| WindowScopeHost::new(cx));
            let other_owner = other.read_with(other_cx, |h, _| h.owner.clone());
            other_owner.update(other_cx, |o, cx| {
                o.enabled = false;
                cx.notify();
            });
            focus_window_scope(&other, other_cx);
            other_cx.update(|w, cx| {
                assert!(!w.is_action_available(&WindowScopeDismiss, cx));
                assert!(
                    !w.context_stack()
                        .iter()
                        .any(|c| c.contains("WindowEscapeScope"))
                );
            });
            other_cx.simulate_keystrokes("escape");
            assert!(other.read_with(other_cx, |h, _| h.events.borrow().is_empty()));
            assert_eq!(
                *events.borrow(),
                ["window", "window"],
                "another window cannot call the first owner's scope"
            );
        }
    }
    #[gpui::test]
    fn failed_prepaint_transaction_retries_the_same_accessibility_id_without_leaking_children(
        cx: &mut TestAppContext,
    ) {
        struct Retry;
        impl Render for Retry {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .id("transaction-parent")
                    .role(accesskit::Role::Group)
                    .aria_label("Transaction parent")
                    .child(
                        crate::canvas(
                            |_, window, _| {
                                if !window.a11y.is_active() {
                                    return;
                                }
                                let rejected: Result<(), ()> = window.transact(|window| {
                                    let mut node = accesskit::Node::new(accesskit::Role::Button);
                                    node.set_label("Rejected attempt");
                                    assert!(
                                        window.a11y.nodes.push(accesskit::NodeId(900_001), node)
                                    );
                                    window.a11y.nodes.pop();
                                    Err(())
                                });
                                assert!(rejected.is_err());
                                let mut node = accesskit::Node::new(accesskit::Role::Button);
                                node.set_label("Accepted retry");
                                assert!(window.a11y.nodes.push(accesskit::NodeId(900_001), node));
                                window.a11y.nodes.pop();
                            },
                            |_, _, _, _| {},
                        )
                        .size(px(40.)),
                    )
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Retry);
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().expect("AX tree"));
        assert!(tree.contains("Accepted retry"));
        assert!(!tree.contains("Rejected attempt"));
    }
}

#[cfg(test)]
mod pointer_events_tests {
    use super::*;
    use crate::{
        Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext, div, point, px,
    };
    use std::{cell::Cell, rc::Rc};

    #[derive(Clone, Default)]
    struct Counts {
        renders: Rc<Cell<usize>>,
        clicks: Rc<Cell<usize>>,
        moves: Rc<Cell<usize>>,
        hovers: Rc<Cell<usize>>,
        wheels: Rc<Cell<usize>>,
        touches: Rc<Cell<usize>>,
        keys: Rc<Cell<usize>>,
        behind: Rc<Cell<usize>>,
        sibling: Rc<Cell<usize>>,
    }
    struct Probe {
        counts: Counts,
        focus: FocusHandle,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.counts.renders.set(self.counts.renders.get() + 1);
            let clicks = self.counts.clicks.clone();
            let moves = self.counts.moves.clone();
            let hovers = self.counts.hovers.clone();
            let wheels = self.counts.wheels.clone();
            let keys = self.counts.keys.clone();
            let touches = self.counts.touches.clone();
            div()
                .id("pointer-scope-child")
                .occlude()
                .size(px(80.))
                .role(crate::Role::Button)
                .aria_label("Pointer child")
                .track_focus(&self.focus)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .on_mouse_move(move |_, _, _| moves.set(moves.get() + 1))
                .on_hover(move |inside, _, _| {
                    if *inside {
                        hovers.set(hovers.get() + 1);
                    }
                })
                .on_scroll(move |_, _, _| wheels.set(wheels.get() + 1))
                .on_key_down(move |event, _, _| {
                    if event.keystroke.key == "k" {
                        keys.set(keys.get() + 1);
                    }
                })
                .child(
                    crate::canvas(
                        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                        move |_, hitbox, window, _| {
                            let touches = touches.clone();
                            window.on_mouse_event(
                                move |_: &crate::TouchDragEvent, phase, window, _| {
                                    if phase == crate::DispatchPhase::Bubble
                                        && hitbox.is_hovered(window)
                                    {
                                        touches.set(touches.get() + 1);
                                    }
                                },
                            );
                        },
                    )
                    .size(px(20.)),
                )
        }
    }
    #[derive(Clone, Copy)]
    enum Placement {
        Inline,
        Deferred,
    }
    struct Harness {
        enabled: bool,
        placement: Placement,
        child: Entity<Probe>,
        counts: Counts,
    }
    impl Harness {
        fn new(enabled: bool, placement: Placement, cx: &mut Context<Self>) -> Self {
            let counts = Counts::default();
            let child = cx.new(|cx| Probe {
                counts: counts.clone(),
                focus: cx.focus_handle(),
            });
            Self {
                enabled,
                placement,
                child,
                counts,
            }
        }
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let child = self
                .child
                .clone()
                .cached(crate::StyleRefinement::default().size(px(80.)));
            let child = match self.placement {
                Placement::Inline => child.into_any_element(),
                Placement::Deferred => crate::deferred(crate::deferred(child)).into_any_element(),
            };
            let behind = self.counts.behind.clone();
            let sibling = self.counts.sibling.clone();
            div()
                .id("scope-root")
                .relative()
                .size(px(200.))
                .child(
                    div()
                        .id("behind")
                        .absolute()
                        .left_0()
                        .top_0()
                        .size(px(80.))
                        .on_click(move |_, _, _| behind.set(behind.get() + 1)),
                )
                .child(
                    div()
                        .id("pointer-boundary")
                        .absolute()
                        .left_0()
                        .top_0()
                        .size(px(80.))
                        .pointer_events(self.enabled)
                        .child(div().pointer_events(true).child(child)),
                )
                .child(
                    div()
                        .id("sibling")
                        .absolute()
                        .left_0()
                        .top(px(100.))
                        .w(px(80.))
                        .h(px(40.))
                        .on_click(move |_, _, _| sibling.set(sibling.get() + 1)),
                )
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
        });
    }
    fn wheel_and_touch(cx: &mut VisualTestContext) {
        cx.simulate_event(crate::ScrollEvent {
            position: point(px(10.), px(10.)),
            delta: crate::ScrollDelta::Pixels(point(px(0.), px(5.))),
            modifiers: crate::Modifiers::default(),
            touch_phase: crate::TouchPhase::Moved,
            source: crate::ScrollSource::Pointer,
        });
        cx.simulate_event(crate::TouchDragEvent {
            phase: crate::TouchPhase::Started,
            start_position: point(px(10.), px(10.)),
            position: point(px(10.), px(10.)),
        });
    }

    #[gpui::test]
    fn pointer_scope_blocks_descendants_and_replays_cache_deferred_without_losing_keys_or_ax(
        cx: &mut TestAppContext,
    ) {
        for placement in [Placement::Inline, Placement::Deferred] {
            let (view, cx) = cx.add_window_view(|_, cx| Harness::new(true, placement, cx));
            cx.update(|window, _| {
                window.simulate_a11y_activation().expect("AX activation");
            });
            draw(cx);
            let counts = view.read_with(cx, |view, _| view.counts.clone());
            let rendered = counts.renders.get();
            draw(cx);
            assert_eq!(
                counts.renders.get(),
                rendered,
                "Unchanged cached subtree must actually be reused"
            );
            cx.simulate_mouse_move(point(px(10.), px(10.)), None, crate::Modifiers::default());
            cx.simulate_click(point(px(10.), px(10.)), crate::Modifiers::default());
            wheel_and_touch(cx);
            assert!(counts.clicks.get() > 0 && counts.moves.get() > 0 && counts.hovers.get() > 0);
            assert!(counts.wheels.get() > 0 && counts.touches.get() > 0);
            view.update(cx, |view, cx| {
                view.enabled = false;
                cx.notify();
            });
            draw(cx);
            assert!(
                counts.renders.get() > rendered,
                "Pointer scope changes must invalidate a cached child's input registration"
            );
            let before = (
                counts.clicks.get(),
                counts.moves.get(),
                counts.hovers.get(),
                counts.wheels.get(),
                counts.touches.get(),
            );
            cx.simulate_mouse_move(point(px(10.), px(10.)), None, crate::Modifiers::default());
            cx.simulate_click(point(px(10.), px(10.)), crate::Modifiers::default());
            wheel_and_touch(cx);
            assert_eq!(
                (
                    counts.clicks.get(),
                    counts.moves.get(),
                    counts.hovers.get(),
                    counts.wheels.get(),
                    counts.touches.get()
                ),
                before
            );
            assert_eq!(
                counts.behind.get(),
                1,
                "Suppressed descendants must allow click-through"
            );
            cx.simulate_click(point(px(10.), px(110.)), crate::Modifiers::default());
            assert_eq!(
                counts.sibling.get(),
                1,
                "Suppression must end before siblings"
            );
            let focus = view.read_with(cx, |view, cx| view.child.read(cx).focus.clone());
            cx.update(|window, cx| {
                window.focus(&focus, cx);
                window.draw(cx).clear(cx);
            });
            cx.simulate_key_press("k");
            assert_eq!(counts.keys.get(), 1);
            cx.simulate_key_press("enter");
            assert_eq!(
                counts.clicks.get(),
                before.0 + 1,
                "Keyboard activation must remain available"
            );
            cx.update(|window, _| {
                assert!(focus.is_focused(window));
                assert!(
                    window
                        .debug_a11y_tree_json()
                        .expect("AX tree")
                        .contains("Pointer child")
                );
                assert!(!window.are_pointer_events_disabled());
            });
            view.update(cx, |view, cx| {
                view.enabled = true;
                cx.notify();
            });
            draw(cx);
            cx.simulate_click(point(px(10.), px(10.)), crate::Modifiers::default());
            assert_eq!(
                counts.clicks.get(),
                before.0 + 2,
                "Re-enabling must restore pointer activation"
            );
        }
    }

    #[gpui::test]
    fn pointer_scope_is_window_local_and_nested_scopes_restore_their_parent(
        cx: &mut TestAppContext,
    ) {
        let first = cx.add_window(|_, cx| Harness::new(false, Placement::Inline, cx));
        let second = cx.add_window(|_, cx| Harness::new(true, Placement::Inline, cx));
        for (handle, ignored) in [(first, true), (second, false)] {
            cx.update_window(handle.into(), |_, window, cx| {
                window.draw(cx).clear(cx);
                let found = window
                    .rendered_frame
                    .hitboxes
                    .iter()
                    .filter(|hitbox| hitbox.bounds.size == crate::size(px(80.), px(80.)));
                assert_eq!(
                    found
                        .filter(|hitbox| hitbox.behavior == HitboxBehavior::IgnorePointer)
                        .count()
                        > 0,
                    ignored
                );
                assert!(!window.are_pointer_events_disabled());
            })
            .unwrap();
        }
        cx.update_window(second.into(), |_, window, _| {
            window.with_pointer_events_disabled(|window| {
                assert!(window.are_pointer_events_disabled());
                window.with_pointer_events_disabled(|window| {
                    assert!(window.are_pointer_events_disabled())
                });
                assert!(window.are_pointer_events_disabled());
            });
            assert!(!window.are_pointer_events_disabled());
        })
        .unwrap();
    }
}

#[cfg(test)]
mod svg_stroke_progress_cache_tests {
    use super::*;
    use crate::{Context, Render, TestAppContext, div, svg};
    use std::hash::{Hash, Hasher};
    const CHECK: &[u8] = include_bytes!("../../../registry/assets/icons/check-stroke.svg");
    struct Example {
        progress: Option<f32>,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut icon = svg().data(CHECK).size(px(24.));
            if let Some(progress) = self.progress {
                icon = icon
                    .stroke_progress(progress)
                    .stroke_direction(crate::SvgStrokeDirection::Reverse);
            }
            div().child(icon)
        }
    }
    #[crate::test]
    fn animated_svg_strokes_use_no_raster_atlas_entries_per_frame(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Example { progress: None });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let params = cx.update(|window, _| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            CHECK.hash(&mut hasher);
            RenderSvgParams {
                path: format!("__binary_svg__{}", hasher.finish()).into(),
                size: crate::size(
                    DevicePixels((24. * window.scale_factor() * SMOOTH_SVG_SCALE_FACTOR) as i32),
                    DevicePixels((24. * window.scale_factor() * SMOOTH_SVG_SCALE_FACTOR) as i32),
                ),
                stroke_width: None,
            }
        });
        cx.update(|window, _| {
            assert!(
                window.sprite_atlas.contains(&params.clone().into()),
                "normal SVG must establish the expected atlas key"
            );
            window.sprite_atlas.remove(&params.clone().into());
        });
        for frame in 0..40 {
            view.update(cx, |view, cx| {
                view.progress = Some(frame as f32 / 39.);
                cx.notify();
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                assert!(!window.sprite_atlas.contains(&params.clone().into()));
            });
        }
    }
}

#[cfg(test)]
mod pointer_lock_tests {
    use super::*;
    use crate::{RelativeMouseMoveEvent, TestAppContext};

    struct LockView;
    impl Render for LockView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::div()
        }
    }

    #[gpui::test]
    fn unsupported_lock_and_missing_capture_do_not_acquire(cx: &mut TestAppContext) {
        let handle = cx.open_window(size(px(200.), px(100.)), |_, _| LockView);
        handle.update(cx, |_, window, _| {
            assert!(!window.supports_pointer_lock());
            let owner = HitboxId(700);
            assert!(window.lock_pointer(owner).is_err());
            window.capture_pointer(owner);
            assert!(window.lock_pointer(owner).is_err());
            assert_eq!(window.pointer_lock(), None);
        }).unwrap();
    }

    #[gpui::test]
    fn stale_token_cannot_unlock_new_owner_and_release_cleans_up(cx: &mut TestAppContext) {
        let handle = cx.open_window(size(px(200.), px(100.)), |_, _| LockView);
        cx.test_window(handle.into()).simulate_pointer_lock_support(true);
        handle.update(cx, |_, window, _| {
            window.capture_pointer(HitboxId(701));
            let first = window.lock_pointer(HitboxId(701)).unwrap();
            window.unlock_pointer(first).unwrap();
            window.capture_pointer(HitboxId(702));
            let second = window.lock_pointer(HitboxId(702)).unwrap();
            assert_ne!(first, second);
            assert!(window.unlock_pointer(first).is_err());
            assert_eq!(window.pointer_lock(), Some(second));
            window.retain_pointer_lock(second, HitboxId(703)).unwrap();
            assert_eq!(window.captured_hitbox(), Some(HitboxId(703)));
            window.release_pointer();
            assert_eq!(window.pointer_lock(), None);
        }).unwrap();
    }

    #[gpui::test]
    fn relative_input_preserves_absolute_position_and_mouseup_releases(cx: &mut TestAppContext) {
        let handle = cx.open_window(size(px(200.), px(100.)), |_, _| LockView);
        cx.test_window(handle.into()).simulate_pointer_lock_support(true);
        handle.update(cx, |_, window, cx| {
            let position = point(px(42.), px(21.));
            window.mouse_position = position;
            window.capture_pointer(HitboxId(704));
            let token = window.lock_pointer(HitboxId(704)).unwrap();
            window.dispatch_event(PlatformInput::RelativeMouseMove(RelativeMouseMoveEvent {
                delta: point(px(15.), px(-4.)),
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            }), cx);
            assert_eq!(window.mouse_position(), position);
            assert_eq!(window.pointer_lock(), Some(token));
            window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1,
            }), cx);
            assert_eq!(window.pointer_lock(), None);
            assert_eq!(window.captured_hitbox(), None);
        }).unwrap();
    }

    #[gpui::test]
    fn native_loss_and_focus_loss_invalidate_session(cx: &mut TestAppContext) {
        let handle = cx.open_window(size(px(200.), px(100.)), |_, _| LockView);
        let platform = cx.test_window(handle.into());
        platform.simulate_pointer_lock_support(true);
        let token = handle.update(cx, |_, window, _| {
            window.capture_pointer(HitboxId(705));
            window.lock_pointer(HitboxId(705)).unwrap()
        }).unwrap();
        platform.simulate_pointer_lock_loss();
        handle.update(cx, |_, window, cx| {
            assert_eq!(window.pointer_lock(), None);
            window.unlock_pointer(token).unwrap();
            window.capture_pointer(HitboxId(706));
            window.lock_pointer(HitboxId(706)).unwrap();
            window.blur(cx);
            assert_eq!(window.pointer_lock(), None);
        }).unwrap();
    }

    #[gpui::test]
    fn absent_owner_is_released_after_frame(cx: &mut TestAppContext) {
        let handle = cx.open_window(size(px(200.), px(100.)), |_, _| LockView);
        cx.test_window(handle.into()).simulate_pointer_lock_support(true);
        handle.update(cx, |_, window, _| {
            window.capture_pointer(HitboxId(707));
            window.lock_pointer(HitboxId(707)).unwrap();
            window.refresh();
        }).unwrap();
        cx.run_until_parked();
        handle.update(cx, |_, window, _| assert_eq!(window.pointer_lock(), None)).unwrap();
    }
}
