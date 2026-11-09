use gpui::{
    AnyElement, App, Div, ElementId, ImageSource, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Refineable, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, StyledImage, Task, Window, div, img,
};
use std::{rc::Rc, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarLoadingStatus {
    Idle,
    Loading,
    Loaded,
    Error,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvatarState {
    pub status: AvatarLoadingStatus,
    pub error: Option<SharedString>,
}
type StatusHandler = Rc<dyn Fn(&AvatarState, &mut Window, &mut App)>;

/// An image part loaded through GPUI's shared asset and image caches.
pub struct AvatarImage {
    source: ImageSource,
    style: StyleRefinement,
    fit: ObjectFit,
    change: Option<StatusHandler>,
}
impl AvatarImage {
    pub fn new(source: impl Into<ImageSource>) -> Self {
        Self {
            source: source.into(),
            style: StyleRefinement::default(),
            fit: ObjectFit::Contain,
            change: None,
        }
    }
    pub fn object_fit(mut self, fit: ObjectFit) -> Self {
        self.fit = fit;
        self
    }
    pub fn on_loading_status_change(
        mut self,
        handler: impl Fn(&AvatarState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(handler));
        self
    }
}
impl Styled for AvatarImage {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Caller-supplied content shown while no loaded image is available. The delay
/// starts when this part mounts; an already-visible fallback is never re-hidden.
pub struct AvatarFallback {
    element: Div,
    delay: Duration,
}
impl AvatarFallback {
    pub fn new() -> Self {
        Self {
            element: div(),
            delay: Duration::ZERO,
        }
    }
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}
impl Default for AvatarFallback {
    fn default() -> Self {
        Self::new()
    }
}
impl Styled for AvatarFallback {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for AvatarFallback {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children);
    }
}
struct Runtime {
    published: Option<AvatarState>,
    delay: Duration,
    passed: bool,
    timer: Option<Task<()>>,
}
/// Coordinates image visibility and fallback timing without choosing a size,
/// shape, color, or focus behavior. Images and fallback content share one name.
#[derive(IntoElement)]
pub struct Avatar {
    id: ElementId,
    element: Stateful<Div>,
    label: Option<SharedString>,
    image: Option<AvatarImage>,
    fallback: Option<AvatarFallback>,
}
impl Avatar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            label: None,
            image: None,
            fallback: None,
        }
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn image(mut self, image: AvatarImage) -> Self {
        self.image = Some(image);
        self
    }
    pub fn fallback(mut self, fallback: AvatarFallback) -> Self {
        self.fallback = Some(fallback);
        self
    }
}
impl Styled for Avatar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for Avatar {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children);
    }
}
impl RenderOnce for Avatar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let runtime =
            window.use_keyed_state((self.id.clone(), "avatar-runtime"), cx, |_, _| Runtime {
                published: None,
                delay: Duration::ZERO,
                passed: false,
                timer: None,
            });
        let loaded = self
            .image
            .as_ref()
            .and_then(|image| image.source.load(window, cx));
        let state = match &loaded {
            Some(Ok(_)) => AvatarState {
                status: AvatarLoadingStatus::Loaded,
                error: None,
            },
            Some(Err(error)) => AvatarState {
                status: AvatarLoadingStatus::Error,
                error: Some(error.to_string().into()),
            },
            None => AvatarState {
                status: if self.image.is_some() {
                    AvatarLoadingStatus::Loading
                } else {
                    AvatarLoadingStatus::Idle
                },
                error: None,
            },
        };
        let delay = self.fallback.as_ref().map(|f| f.delay);
        let (changed, visible) = runtime.update(cx, |runtime, cx| {
            let changed = runtime.published.as_ref() != Some(&state);
            runtime.published = Some(state.clone());
            match delay {
                Some(delay) => {
                    if delay.is_zero() {
                        runtime.passed = true;
                        runtime.timer = None;
                    } else if !runtime.passed && (runtime.timer.is_none() || runtime.delay != delay)
                    {
                        runtime.timer = Some(cx.spawn_in(window, async move |runtime, cx| {
                            cx.background_executor().timer(delay).await;
                            if runtime.upgrade().is_none() {
                                return;
                            }
                            runtime
                                .update_in(cx, |runtime, window, cx| {
                                    runtime.passed = true;
                                    runtime.timer = None;
                                    window.refresh();
                                    cx.notify();
                                })
                                .expect("mounted Avatar's window remains alive");
                        }));
                    }
                    runtime.delay = delay;
                }
                None => {
                    runtime.passed = false;
                    runtime.timer = None;
                    runtime.delay = Duration::ZERO;
                }
            }
            (changed, runtime.passed)
        });
        if let Some(label) = self.label {
            self.element = self.element.role(Role::Image).aria_label(label);
        }
        if let Some(image) = self.image {
            if changed {
                if let Some(change) = image.change {
                    window.defer(cx, move |w, cx| change(&state, w, cx));
                }
            }
            if let Some(Ok(data)) = loaded {
                let mut element = img(data).object_fit(image.fit);
                element.style().refine(&image.style);
                self.element = self.element.child(element);
                return self.element;
            }
        }
        if visible {
            if let Some(fallback) = self.fallback {
                self.element = self.element.child(fallback.element);
            }
        }
        self.element
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, ImageCacheError, Render, TestAppContext, VisualTestContext};
    use std::sync::Arc;
    struct Probe {
        source: Option<ImageSource>,
        delay: Duration,
        states: Vec<AvatarState>,
        fallback: bool,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut avatar = Avatar::new("avatar")
                .accessibility_label("Lee Taylor")
                .size(gpui::px(32.));
            if let Some(source) = self.source.clone() {
                avatar = avatar.image(
                    AvatarImage::new(source)
                        .size_full()
                        .on_loading_status_change(cx.listener(|v, state: &AvatarState, _, cx| {
                            v.states.push(state.clone());
                            cx.notify();
                        })),
                );
            }
            if self.fallback {
                let mut fallback = AvatarFallback::new().delay(self.delay).child("LT");
                fallback.element = fallback.element.debug_selector(|| "fallback".into());
                avatar = avatar.fallback(fallback);
            }
            avatar
        }
    }
    fn frame(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            crate::test_support::draw(cx);
            cx.run_until_parked();
        }
    }
    fn pending() -> ImageSource {
        ImageSource::Custom(Arc::new(|_, _| None))
    }
    fn failed() -> ImageSource {
        ImageSource::Custom(Arc::new(|_, _| {
            Some(Err(ImageCacheError::Asset(
                "Avatar test image failed".into(),
            )))
        }))
    }
    fn image() -> ImageSource {
        Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            include_bytes!("../../gpui/examples/image/app-icon.png").to_vec(),
        ))
        .into()
    }
    #[gpui::test]
    fn loading_delay_loaded_source_and_removal_share_one_fallback(cx: &mut TestAppContext) {
        let (v, cx) = cx.add_window_view(|_, _| Probe {
            source: Some(pending()),
            delay: Duration::from_millis(600),
            states: Vec::new(),
            fallback: true,
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_none());
        cx.executor().advance_clock(Duration::from_millis(599));
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_none());
        cx.executor().advance_clock(Duration::from_millis(2));
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_some());
        v.update(cx, |v, cx| {
            v.source = Some(image());
            cx.notify();
        });
        frame(cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).states.last().unwrap().status,
                AvatarLoadingStatus::Loaded
            )
        });
        assert!(cx.debug_bounds("fallback").is_none());
        v.update(cx, |v, cx| {
            v.source = None;
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_some());
    }
    #[gpui::test]
    fn error_details_are_reported_once_and_source_replacement_ignores_old_content(
        cx: &mut TestAppContext,
    ) {
        let (v, cx) = cx.add_window_view(|_, _| Probe {
            source: Some(failed()),
            delay: Duration::ZERO,
            states: Vec::new(),
            fallback: true,
        });
        frame(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.states.len(), 1);
            assert_eq!(v.states[0].status, AvatarLoadingStatus::Error);
            assert!(
                v.states[0]
                    .error
                    .as_ref()
                    .unwrap()
                    .contains("Avatar test image failed")
            );
        });
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).states.len(), 1));
        assert!(cx.debug_bounds("fallback").is_some());
        v.update(cx, |v, cx| {
            v.source = Some(image());
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_none());
        v.update(cx, |v, cx| {
            v.source = Some(pending());
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_some());
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).states.last().unwrap().status,
                AvatarLoadingStatus::Loading
            )
        });
    }
    #[gpui::test]
    fn visible_fallback_is_not_hidden_by_a_later_delay(cx: &mut TestAppContext) {
        let (v, cx) = cx.add_window_view(|_, _| Probe {
            source: None,
            delay: Duration::ZERO,
            states: Vec::new(),
            fallback: true,
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_some());
        v.update(cx, |v, cx| {
            v.delay = Duration::from_secs(1);
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_some());
        v.update(cx, |v, cx| {
            v.fallback = false;
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_none());
        v.update(cx, |v, cx| {
            v.fallback = true;
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_none());
        cx.executor().advance_clock(Duration::from_secs(1));
        frame(cx);
        assert!(cx.debug_bounds("fallback").is_some());
    }
    #[gpui::test]
    fn unmounting_a_delayed_avatar_cancels_its_timer(cx: &mut TestAppContext) {
        struct Root {
            visible: bool,
        }
        impl Render for Root {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let root = div();
                if self.visible {
                    root.child(
                        Avatar::new("delayed").fallback(
                            AvatarFallback::new()
                                .delay(Duration::from_secs(1))
                                .child("LT"),
                        ),
                    )
                } else {
                    root
                }
            }
        }
        let (v, cx) = cx.add_window_view(|_, _| Root { visible: true });
        frame(cx);
        v.update(cx, |v, cx| {
            v.visible = false;
            cx.notify();
        });
        frame(cx);
        cx.executor().advance_clock(Duration::from_secs(2));
        frame(cx);
    }
}
