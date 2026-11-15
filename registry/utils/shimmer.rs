use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ColorSpace, Element,
    ElementId, GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId,
    Oklcha, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Rgba,
    SharedString, StyleRefinement, Styled, StyledText, Window, div,
    linear_color_stop, linear_gradient, px,
};
use kinu_ui::{ColorScheme, Direction};
use std::time::Duration;

/// The half-width of the moving highlight band.
#[derive(Clone, Copy, Debug)]
pub enum ShimmerSpread {
    /// Three zero-character advances plus forty logical pixels.
    Auto,
    Pixels(Pixels),
    /// A fraction of the gradient line length, as in a CSS percentage stop.
    Relative(f32),
}
impl From<Pixels> for ShimmerSpread {
    fn from(value: Pixels) -> Self { Self::Pixels(value) }
}
impl From<f32> for ShimmerSpread {
    fn from(value: f32) -> Self { Self::Relative(value) }
}

/// Native text with a current-color shimmer. Typography and wrapping use GPUI text layout.
#[derive(IntoElement)]
pub struct Shimmer {
    id: ElementId,
    text: SharedString,
    style: StyleRefinement,
    duration: Duration,
    color: Option<Hsla>,
    spread: ShimmerSpread,
    angle: f32,
    once: bool,
    reverse: bool,
    enabled: bool,
    direction: Direction,
}
impl Shimmer {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self { id: id.into(), text: text.into(), style: StyleRefinement::default(),
            duration: Duration::from_secs(2), color: None, spread: ShimmerSpread::Auto,
            angle: 20., once: false, reverse: false, enabled: true, direction: Direction::Ltr }
    }
    pub fn duration(mut self, value: Duration) -> Self {
        assert!(!value.is_zero(), "Shimmer duration must be positive");
        self.duration = value; self
    }
    pub fn color(mut self, value: impl Into<Hsla>) -> Self { self.color = Some(value.into()); self }
    pub fn spread(mut self, value: impl Into<ShimmerSpread>) -> Self {
        let value = value.into();
        let length = match value { ShimmerSpread::Auto => 0., ShimmerSpread::Pixels(p) => p.as_f32(), ShimmerSpread::Relative(p) => p };
        assert!(length.is_finite() && length >= 0., "Shimmer spread must be finite and nonnegative");
        self.spread = value; self
    }
    pub fn angle(mut self, value: f32) -> Self {
        assert!(value.is_finite(), "Shimmer angle must be finite"); self.angle = value; self
    }
    pub fn once(mut self, value: bool) -> Self { self.once = value; self }
    pub fn reverse(mut self, value: bool) -> Self { self.reverse = value; self }
    pub fn enabled(mut self, value: bool) -> Self { self.enabled = value; self }
    pub fn direction(mut self, value: Direction) -> Self { self.direction = value; self }
}
impl Styled for Shimmer {
    fn style(&mut self) -> &mut StyleRefinement { &mut self.style }
}
impl RenderOnce for Shimmer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut container = div();
        *container.style() = self.style;
        if !self.enabled || cx.reduce_motion() {
            return container.child(StyledText::new(self.text)).into_any_element();
        }
        let animation = Animation::new(self.duration);
        let animation = if self.once { animation } else { animation.repeat() };
        // CSS's RTL selector overrides animation-direction, including shimmer-reverse.
        let reverse = self.reverse || self.direction == Direction::Rtl;
        let text = ShimmerText {
            text: self.text, child: None, base: Hsla::transparent_black(),
            highlight: self.color, dark: ColorScheme::current(window, cx) == ColorScheme::Dark,
            spread: self.spread, auto_spread: px(0.), angle: self.angle,
            phase: 0.,
        }.with_animation(self.id, animation, move |mut text, phase| {
            text.phase = if reverse { 1. - phase } else { phase }; text
        });
        container.child(text).into_any_element()
    }
}

struct ShimmerText {
    text: SharedString,
    child: Option<AnyElement>,
    base: Hsla,
    highlight: Option<Hsla>,
    dark: bool,
    spread: ShimmerSpread,
    auto_spread: Pixels,
    angle: f32,
    phase: f32,
}
impl IntoElement for ShimmerText {
    type Element = Self;
    fn into_element(self) -> Self { self }
}
impl Element for ShimmerText {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let style = window.text_style();
        self.base = style.color;
        let font = cx.text_system().resolve_font(&style.font());
        let advance = cx.text_system().ch_advance(font, style.font_size.to_pixels(window.rem_size()))
            .expect("Shimmer could not measure the inherited font's zero-character advance");
        self.auto_spread = advance * 3. + px(40.);
        // Opaque glyphs are the mask; currentColor alpha belongs to the gradient once.
        let mut child = div().text_color(Hsla::white()).child(StyledText::new(self.text.clone())).into_any_element();
        let layout = child.request_layout(window, cx);
        self.child = Some(child);
        (layout, ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.as_mut().expect("Shimmer layout must precede prepaint").prepaint(window, cx);
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let [l, c, h, a] = Oklcha::from(Rgba::from(self.base)).components();
        let highlight = self.highlight.unwrap_or_else(|| Hsla::from(if self.dark {
            Oklcha::new((l + 0.4).max(0.8).min(1.), c, h, (a + 0.4).min(1.))
        } else { Oklcha::new(l, c, h, a * 0.2) }));
        let middle = Hsla::from(Oklcha::from(Rgba::from(highlight)).mix(Oklcha::from(Rgba::from(self.base)), 0.5));
        let width = bounds.size.width.as_f32();
        let height = bounds.size.height.as_f32();
        let radians = self.angle.to_radians();
        let normal = [radians.cos(), radians.sin()];
        let background_extra = match self.spread {
            ShimmerSpread::Auto => self.auto_spread.as_f32(),
            ShimmerSpread::Pixels(p) => p.as_f32(),
            ShimmerSpread::Relative(p) => width * p,
        };
        let gradient_width = (2. * width + 2. * background_extra) * normal[0].abs() + height * normal[1].abs();
        let spread = match self.spread {
            ShimmerSpread::Relative(p) => gradient_width * p,
            _ => background_extra,
        };
        let center_x = -background_extra + (width + 2. * background_extra) * self.phase;
        let center = (bounds.origin.x.as_f32() + center_x) * normal[0] + (bounds.origin.y.as_f32() + height * 0.5) * normal[1];
        let stops = [center - spread, center - spread * 0.5, center, center + spread * 0.5, center + spread];
        let colors = [self.base, middle, highlight, middle, self.base];
        let child = self.child.as_mut().expect("Shimmer layout must precede paint");
        window.paint_alpha_mask(|window| {
            paint_band(bounds, normal, stops, colors, window);
        }, |window| child.paint(window, cx)).expect("Shimmer requires the platform's alpha-mask renderer");
    }
}

fn projection(point: Point<Pixels>, normal: [f32; 2]) -> f32 {
    point.x.as_f32() * normal[0] + point.y.as_f32() * normal[1]
}

// Clip each exact CSS stop interval, rather than approximating it with opacity layers.
fn clip_plane(vertices: Vec<Point<Pixels>>, normal: [f32; 2], stop: f32, lower: bool) -> Vec<Point<Pixels>> {
    let mut result = Vec::with_capacity(6);
    for index in 0..vertices.len() {
        let from = vertices[index];
        let to = vertices[(index + 1) % vertices.len()];
        let a = projection(from, normal) - stop;
        let b = projection(to, normal) - stop;
        let inside_a = if lower { a >= 0. } else { a <= 0. };
        let inside_b = if lower { b >= 0. } else { b <= 0. };
        if inside_a { result.push(from); }
        if inside_a != inside_b { result.push(from + (to - from) * (a / (a - b))); }
    }
    result
}

fn paint_band(bounds: Bounds<Pixels>, normal: [f32; 2], stops: [f32; 5], colors: [Hsla; 5], window: &mut Window) {
    for interval in 0..6 {
        let mut vertices = vec![bounds.origin, bounds.top_right(), bounds.bottom_right(), bounds.bottom_left()];
        if interval > 0 { vertices = clip_plane(vertices, normal, stops[interval - 1], true); }
        if interval < 5 { vertices = clip_plane(vertices, normal, stops[interval], false); }
        if vertices.len() < 3 { continue; }
        let mut path = PathBuilder::fill();
        path.move_to(vertices[0]);
        for vertex in &vertices[1..] { path.line_to(*vertex); }
        path.close();
        let path = path.build().expect("Shimmer band polygon must form a valid path");
        if interval == 0 || interval == 5 {
            window.paint_path(path, colors[0]);
        } else {
            let bounds = path.bounds;
            let width = bounds.size.width.as_f32();
            let height = bounds.size.height.as_f32();
            if width <= 0. || height <= 0. { continue; }
            // GPUI normalizes its gradient direction for the quad's aspect ratio.
            let angle = (normal[1] / height).atan2(normal[0] / width).to_degrees() + 90.;
            let dominant = if normal[0].abs() > normal[1].abs() { width } else { height };
            let origin = projection(bounds.center(), normal);
            let from = (stops[interval - 1] - origin) / dominant + 0.5;
            let to = (stops[interval] - origin) / dominant + 0.5;
            window.paint_path(path, linear_gradient(angle, linear_color_stop(colors[interval - 1], from), linear_color_stop(colors[interval], to)).color_space(ColorSpace::Oklab));
        }
    }
}
