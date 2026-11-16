// todo("windows"): remove
#![cfg_attr(windows, allow(dead_code))]

use collections::FxHashMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    AtlasTextureId, AtlasTile, Background, Bounds, ContentMask, Corners, Edges, Hsla, Pixels,
    Point, Radians, ScaledPixels, Size, bounds_tree::BoundsTree, point,
};
use std::{
    fmt::Debug,
    iter::Peekable,
    ops::{Add, Range, Sub},
    slice,
    sync::Arc,
};

#[allow(non_camel_case_types, unused)]
#[expect(missing_docs)]
pub type PathVertex_ScaledPixels = PathVertex<ScaledPixels>;

#[expect(missing_docs)]
pub type DrawOrder = u32;

/// A boolean stored as a `u32` so that GPU-facing structs contain no
/// compiler-inserted padding bytes, which would be undefined behavior to
/// reinterpret as `&[u8]` when writing instance buffers. Guaranteed to be
/// `0` or `1` by construction; shaders read it as a `u32`/`uint`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct PaddedBool32(u32);

impl From<bool> for PaddedBool32 {
    fn from(value: bool) -> Self {
        PaddedBool32(value as u32)
    }
}

/// A separable blend operation applied to an isolated source group and its backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendMode {
    /// Selects the darker source/backdrop channel before alpha compositing.
    Darken,
    /// Selects the lighter source/backdrop channel before alpha compositing.
    Lighten,
}

/// A pass in paint order when a scene contains isolated compositing effects.
#[doc(hidden)]
pub enum ScenePass<'a> {
    Paint(Scene),
    AlphaMask { content: &'a Scene, mask: &'a Scene },
    Blend { content: &'a Scene, mode: BlendMode },
}

const AXIS_IDENTITY: Point<f32> = Point { x: 1., y: 1. };

#[derive(Default)]
struct PrimitiveAxes {
    quads: Vec<Point<f32>>,
    shadows: Vec<Point<f32>>,
    underlines: Vec<Point<f32>>,
    polychrome_sprites: Vec<Point<f32>>,
    backdrop_blurs: Vec<Point<f32>>,
}
fn record_axis(axes: &mut Vec<Point<f32>>, index: usize, scale: Point<f32>) {
    if scale != AXIS_IDENTITY || !axes.is_empty() {
        if axes.is_empty() { axes.resize(index, AXIS_IDENTITY); }
        assert_eq!(axes.len(), index, "Primitive axis metadata lost index alignment");
        axes.push(scale);
    }
}
fn sort_with_axes<T, K: Ord>(items: &mut Vec<T>, axes: &mut Vec<Point<f32>>, key: impl Fn(&T) -> K) {
    if axes.is_empty() { items.sort_by_key(key); return; }
    assert_eq!(items.len(), axes.len(), "Primitive axis metadata lost sort alignment");
    let mut pairs = items.drain(..).zip(axes.drain(..)).collect::<Vec<_>>();
    pairs.sort_by_key(|(item, _)| key(item));
    for (item, axis) in pairs { items.push(item); axes.push(axis); }
}

#[derive(Default)]
#[expect(missing_docs)]
pub struct Scene {
    paint_scope: u64,
    axes: PrimitiveAxes,
    pub(crate) paint_operations: Vec<PaintOperation>,
    primitive_bounds: BoundsTree<ScaledPixels>,
    layer_stack: Vec<DrawOrder>,
    pub shadows: Vec<Shadow>,
    pub quads: Vec<Quad>,
    pub paths: Vec<Path<ScaledPixels>>,
    pub underlines: Vec<Underline>,
    pub monochrome_sprites: Vec<MonochromeSprite>,
    pub subpixel_sprites: Vec<SubpixelSprite>,
    pub polychrome_sprites: Vec<PolychromeSprite>,
    pub surfaces: Vec<PaintSurface>,
    /// Backdrop-blur regions — deliberately OUTSIDE the primitive batch
    /// stream: the renderer breaks its render pass at each blur's order to
    /// snapshot the framebuffer (macOS Metal; other renderers ignore them).
    pub backdrop_blurs: Vec<BackdropBlur>,
    has_compositing_effects: bool,
    has_blends: bool,
}

#[expect(missing_docs)]
impl Scene {
    pub(crate) fn with_paint_scope(paint_scope: u64) -> Self {
        Self { paint_scope, ..Self::default() }
    }

    pub(crate) fn paint_scope(&self) -> u64 { self.paint_scope }

    /// Index existing isolated scenes without copying their paint operations.
    pub(crate) fn collect_paint_scopes(&self, scopes: &mut FxHashMap<u64, Arc<Scene>>) {
        for operation in &self.paint_operations {
            let children: &[&Arc<Scene>] = match operation {
                PaintOperation::AlphaMask { content, mask } => &[content, mask],
                PaintOperation::Blend { content, .. } => &[content],
                _ => &[],
            };
            for child in children {
                if child.paint_scope != 0 {
                    if scopes.contains_key(&child.paint_scope) { continue; }
                    scopes.insert(child.paint_scope, Arc::clone(child));
                }
                child.collect_paint_scopes(scopes);
            }
        }
    }

    /// Returns painted content scenes recursively, excluding alpha-mask geometry.
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn painted_contents(&self) -> Vec<&Self> {
        std::iter::once(self)
            .chain(
                self.paint_operations
                    .iter()
                    .filter_map(|operation| match operation {
                        PaintOperation::AlphaMask { content, .. }
                        | PaintOperation::Blend { content, .. } => Some(content.as_ref()),
                        _ => None,
                    })
                    .flat_map(Self::painted_contents),
            )
            .collect()
    }

    #[doc(hidden)]
    pub fn quads_axis_scales(&self) -> &[Point<f32>] { &self.axes.quads }
    #[doc(hidden)]
    pub fn shadows_axis_scales(&self) -> &[Point<f32>] { &self.axes.shadows }
    #[doc(hidden)]
    pub fn underlines_axis_scales(&self) -> &[Point<f32>] { &self.axes.underlines }
    #[doc(hidden)]
    pub fn polychrome_sprites_axis_scales(&self) -> &[Point<f32>] { &self.axes.polychrome_sprites }
    #[doc(hidden)]
    pub fn backdrop_blurs_axis_scales(&self) -> &[Point<f32>] { &self.axes.backdrop_blurs }
    pub fn clear(&mut self) {
        self.axes.quads.clear(); self.axes.shadows.clear(); self.axes.underlines.clear();
        self.axes.polychrome_sprites.clear(); self.axes.backdrop_blurs.clear();
        self.paint_operations.clear();
        self.primitive_bounds.clear();
        self.layer_stack.clear();
        self.paths.clear();
        self.shadows.clear();
        self.quads.clear();
        self.underlines.clear();
        self.monochrome_sprites.clear();
        self.subpixel_sprites.clear();
        self.polychrome_sprites.clear();
        self.surfaces.clear();
        self.backdrop_blurs.clear();
        self.has_compositing_effects = false;
        self.has_blends = false;
    }

    pub fn len(&self) -> usize {
        self.paint_operations.len()
    }

    /// Returns whether the scene contains no drawable primitives.
    ///
    /// A scene may have paint operations that only open and close empty layers,
    /// so `len() == 0` is not equivalent to having no visible/input-relevant
    /// overlay content.
    pub fn is_empty(&self) -> bool {
        self.shadows.is_empty()
            && self.quads.is_empty()
            && self.paths.is_empty()
            && self.underlines.is_empty()
            && self.monochrome_sprites.is_empty()
            && self.subpixel_sprites.is_empty()
            && self.polychrome_sprites.is_empty()
            && self.surfaces.is_empty()
    }

    pub fn push_layer(&mut self, bounds: Bounds<ScaledPixels>) {
        let order = self.primitive_bounds.insert(bounds);
        self.layer_stack.push(order);
        self.paint_operations
            .push(PaintOperation::StartLayer(bounds));
    }

    pub fn pop_layer(&mut self) {
        self.layer_stack.pop();
        self.paint_operations.push(PaintOperation::EndLayer);
    }

    pub fn insert_backdrop_blur(&mut self, blur: BackdropBlur) {
        self.insert_backdrop_blur_with_axis(blur, AXIS_IDENTITY);
    }
    pub(crate) fn insert_backdrop_blur_with_axis(&mut self, mut blur: BackdropBlur, axis: Point<f32>) {
        let clipped_bounds = blur.bounds.intersect(&blur.content_mask.bounds);
        if clipped_bounds.is_empty() {
            return;
        }
        blur.order = self
            .layer_stack
            .last()
            .copied()
            .unwrap_or_else(|| self.primitive_bounds.insert(clipped_bounds));
        record_axis(&mut self.axes.backdrop_blurs, self.backdrop_blurs.len(), axis);
        self.backdrop_blurs.push(blur);
        self.paint_operations
            .push(if axis == AXIS_IDENTITY { PaintOperation::BackdropBlur(blur) }
                else { PaintOperation::AxisBackdropBlur(blur, axis) });
    }

    pub fn insert_primitive(&mut self, primitive: impl Into<Primitive>) {
        self.insert_primitive_with_axis(primitive.into(), AXIS_IDENTITY);
    }
    pub(crate) fn insert_primitive_with_axis(&mut self, mut primitive: Primitive, axis: Point<f32>) {
        let clipped_bounds = primitive
            .bounds()
            .intersect(&primitive.content_mask().bounds);

        if clipped_bounds.is_empty() {
            return;
        }

        let order = self
            .layer_stack
            .last()
            .copied()
            .unwrap_or_else(|| self.primitive_bounds.insert(clipped_bounds));
        match &mut primitive {
            Primitive::Shadow(shadow) => {
                shadow.order = order;
                record_axis(&mut self.axes.shadows, self.shadows.len(), axis);
                self.shadows.push(*shadow);
            }
            Primitive::Quad(quad) => {
                quad.order = order;
                record_axis(&mut self.axes.quads, self.quads.len(), axis);
                self.quads.push(*quad);
            }
            Primitive::Path(path) => {
                path.order = order;
                path.id = PathId(self.paths.len());
                self.paths.push(path.clone());
            }
            Primitive::Underline(underline) => {
                underline.order = order;
                record_axis(&mut self.axes.underlines, self.underlines.len(), axis);
                self.underlines.push(*underline);
            }
            Primitive::MonochromeSprite(sprite) => {
                sprite.order = order;
                self.monochrome_sprites.push(*sprite);
            }
            Primitive::SubpixelSprite(sprite) => {
                sprite.order = order;
                self.subpixel_sprites.push(*sprite);
            }
            Primitive::PolychromeSprite(sprite) => {
                sprite.order = order;
                record_axis(&mut self.axes.polychrome_sprites, self.polychrome_sprites.len(), axis);
                self.polychrome_sprites.push(*sprite);
            }
            Primitive::Surface(surface) => {
                surface.order = order;
                self.surfaces.push(surface.clone());
            }
        }
        self.paint_operations
            .push(if axis == AXIS_IDENTITY { PaintOperation::Primitive(primitive) }
                else { PaintOperation::AxisPrimitive(primitive, axis) });
    }

    #[doc(hidden)]
    pub fn insert_alpha_mask(&mut self, mut content: Scene, mut mask: Scene) {
        content.finish();
        mask.finish();
        self.push_alpha_mask(Arc::new(content), Arc::new(mask));
    }

    fn push_alpha_mask(&mut self, content: Arc<Scene>, mask: Arc<Scene>) {
        self.has_compositing_effects = true;
        self.paint_operations
            .push(PaintOperation::AlphaMask { content, mask });
    }

    /// Inserts an isolated source group blended against everything painted before it.
    pub fn insert_blend(&mut self, mut content: Scene, mode: BlendMode) {
        content.finish();
        self.push_blend(Arc::new(content), mode);
    }

    fn push_blend(&mut self, content: Arc<Scene>, mode: BlendMode) {
        self.has_compositing_effects = true;
        self.has_blends = true;
        self.paint_operations
            .push(PaintOperation::Blend { content, mode });
    }

    fn replay_operation(&mut self, operation: &PaintOperation) {
        match operation {
            PaintOperation::Primitive(primitive) => self.insert_primitive(primitive.clone()),
            PaintOperation::BackdropBlur(blur) => self.insert_backdrop_blur(*blur),
            PaintOperation::AxisPrimitive(primitive, axis) => self.insert_primitive_with_axis(primitive.clone(), *axis),
            PaintOperation::AxisBackdropBlur(blur, axis) => self.insert_backdrop_blur_with_axis(*blur, *axis),
            PaintOperation::AlphaMask { content, mask } => {
                self.push_alpha_mask(content.clone(), mask.clone());
            }
            PaintOperation::Blend { content, mode } => self.push_blend(content.clone(), *mode),
            PaintOperation::StartLayer(bounds) => self.push_layer(*bounds),
            PaintOperation::EndLayer => self.pop_layer(),
        }
    }

    pub fn replay(&mut self, range: Range<usize>, prev_scene: &Scene) {
        for operation in &prev_scene.paint_operations[range] {
            self.replay_operation(operation);
        }
    }

    #[doc(hidden)]
    pub fn has_blends(&self) -> bool {
        self.has_blends
    }

    #[doc(hidden)]
    pub fn compositing_passes(&self) -> Option<Vec<ScenePass<'_>>> {
        if !self.has_compositing_effects {
            return None;
        }
        Some(
            self.split_passes(|operation| match operation {
                PaintOperation::AlphaMask { content, mask } => {
                    Some(ScenePass::AlphaMask { content, mask })
                }
                PaintOperation::Blend { content, mode } => Some(ScenePass::Blend {
                    content,
                    mode: *mode,
                }),
                _ => None,
            })
            .into_iter()
            .flat_map(|(scene, effect)| [Some(ScenePass::Paint(scene)), effect])
            .flatten()
            .collect(),
        )
    }

    #[doc(hidden)]
    pub fn backdrop_passes(&self) -> Option<Vec<(Scene, Option<BackdropBlur>)>> {
        self.map_backdrop_passes(|blur, _| blur)
    }
    #[doc(hidden)]
    pub fn backdrop_passes_with_axes(&self) -> Option<Vec<(Scene, Option<(BackdropBlur, Point<f32>)>)>> {
        self.map_backdrop_passes(|blur, axes| (blur, axes))
    }
    fn map_backdrop_passes<T>(&self, map: impl Fn(BackdropBlur, Point<f32>) -> T) -> Option<Vec<(Scene, Option<T>)>> {
        if self.backdrop_blurs.is_empty() { return None; }
        Some(self.split_passes(|operation| match operation {
            PaintOperation::BackdropBlur(blur) => Some(map(*blur, AXIS_IDENTITY)),
            PaintOperation::AxisBackdropBlur(blur, axes) => Some(map(*blur, *axes)),
            _ => None,
        }))
    }

    fn split_passes<'a, T>(
        &'a self,
        effect: impl Fn(&'a PaintOperation) -> Option<T>,
    ) -> Vec<(Scene, Option<T>)> {
        let mut passes = Vec::new();
        let mut segment = Scene::default();
        let mut layers = Vec::new();
        for operation in &self.paint_operations {
            if let Some(effect) = effect(operation) {
                segment.finish();
                passes.push((std::mem::take(&mut segment), Some(effect)));
                for bounds in &layers {
                    segment.push_layer(*bounds);
                }
                continue;
            }
            match operation {
                PaintOperation::StartLayer(bounds) => {
                    layers.push(*bounds);
                    segment.push_layer(*bounds);
                }
                PaintOperation::EndLayer => {
                    layers.pop();
                    segment.pop_layer();
                }
                operation => segment.replay_operation(operation),
            }
        }
        segment.finish();
        passes.push((segment, None));
        passes
    }

    /// Replays a range as a self-contained scene, restoring any layers that
    /// were active at the start of the range and closing those still active at
    /// its end.
    pub fn replay_balanced(
        &mut self,
        range: Range<usize>,
        previous_scene: &Scene,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            range.start <= range.end,
            "scene replay range starts after its end"
        );
        let prefix = previous_scene
            .paint_operations
            .get(..range.start)
            .ok_or_else(|| anyhow::anyhow!("scene replay range starts past the scene"))?;
        let operations = previous_scene
            .paint_operations
            .get(range)
            .ok_or_else(|| anyhow::anyhow!("scene replay range ends past the scene"))?;
        let mut active_layers = Vec::new();
        for operation in prefix {
            match operation {
                PaintOperation::StartLayer(bounds) => active_layers.push(*bounds),
                PaintOperation::EndLayer => {
                    anyhow::ensure!(
                        active_layers.pop().is_some(),
                        "source scene closes a layer that is not open"
                    );
                }
                _ => {}
            }
        }

        for bounds in &active_layers {
            self.push_layer(*bounds);
        }
        for operation in operations {
            match operation {
                PaintOperation::Primitive(_)
                | PaintOperation::AxisPrimitive(..)
                | PaintOperation::AxisBackdropBlur(..)
                | PaintOperation::BackdropBlur(_)
                | PaintOperation::AlphaMask { .. }
                | PaintOperation::Blend { .. } => self.replay_operation(operation),
                PaintOperation::StartLayer(bounds) => {
                    active_layers.push(*bounds);
                    self.push_layer(*bounds);
                }
                PaintOperation::EndLayer => {
                    anyhow::ensure!(
                        active_layers.pop().is_some(),
                        "scene replay range closes a layer that is not open"
                    );
                    self.pop_layer();
                }
            }
        }
        for _ in active_layers {
            self.pop_layer();
        }
        Ok(())
    }

    pub fn finish(&mut self) {
        sort_with_axes(&mut self.shadows, &mut self.axes.shadows, |shadow| shadow.order);
        sort_with_axes(&mut self.quads, &mut self.axes.quads, |quad| quad.order);
        self.paths.sort_by_key(|path| path.order);
        sort_with_axes(&mut self.underlines, &mut self.axes.underlines, |underline| underline.order);
        self.monochrome_sprites
            .sort_by_key(|sprite| (sprite.order, sprite.tile.texture_id.index));
        self.subpixel_sprites
            .sort_by_key(|sprite| (sprite.order, sprite.tile.texture_id.index));
        sort_with_axes(&mut self.polychrome_sprites, &mut self.axes.polychrome_sprites,
            |sprite| (sprite.order, sprite.tile.texture_id.index));
        self.surfaces.sort_by_key(|surface| surface.order);
        sort_with_axes(&mut self.backdrop_blurs, &mut self.axes.backdrop_blurs, |blur| blur.order);
    }

    #[cfg_attr(
        all(
            any(target_os = "linux", target_os = "freebsd"),
            not(any(feature = "x11", feature = "wayland"))
        ),
        allow(dead_code)
    )]
    pub fn batches(&self) -> impl Iterator<Item = PrimitiveBatch> + '_ {
        BatchIterator {
            shadows_start: 0,
            shadows_iter: self.shadows.iter().peekable(),
            quads_start: 0,
            quads_iter: self.quads.iter().peekable(),
            paths_start: 0,
            paths_iter: self.paths.iter().peekable(),
            underlines_start: 0,
            underlines_iter: self.underlines.iter().peekable(),
            monochrome_sprites_start: 0,
            monochrome_sprites_iter: self.monochrome_sprites.iter().peekable(),
            subpixel_sprites_start: 0,
            subpixel_sprites_iter: self.subpixel_sprites.iter().peekable(),
            polychrome_sprites_start: 0,
            polychrome_sprites_iter: self.polychrome_sprites.iter().peekable(),
            surfaces_start: 0,
            surfaces_iter: self.surfaces.iter().peekable(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_groups_survive_replay_and_clear_without_losing_order() {
        let mut source = Scene::default();
        source.insert_blend(Scene::default(), BlendMode::Darken);
        let mut nested = Scene::default();
        nested.insert_blend(Scene::default(), BlendMode::Lighten);
        source.insert_alpha_mask(nested, Scene::default());
        let mut replayed = Scene::default();
        replayed.replay_balanced(0..source.len(), &source).unwrap();
        assert!(replayed.has_blends());
        let passes = replayed.compositing_passes().unwrap();
        let modes: Vec<_> = passes
            .iter()
            .filter_map(|pass| match pass {
                ScenePass::Blend { mode, .. } => Some(*mode),
                _ => None,
            })
            .collect();
        assert_eq!(modes, [BlendMode::Darken]);
        let content = passes
            .iter()
            .find_map(|pass| match pass {
                ScenePass::AlphaMask { content, .. } => Some(*content),
                _ => None,
            })
            .unwrap();
        assert!(content.has_blends());
        assert!(
            content
                .compositing_passes()
                .unwrap()
                .iter()
                .any(|pass| matches!(
                    pass,
                    ScenePass::Blend {
                        mode: BlendMode::Lighten,
                        ..
                    }
                ))
        );
        drop(passes);
        replayed.clear();
        assert!(!replayed.has_blends());
        assert!(replayed.compositing_passes().is_none());
    }

    #[test]
    fn painted_contents_include_nested_content_and_exclude_masks() {
        let scene_with_quad = |width: f32| {
            let bounds = Bounds {
                origin: Point::default(),
                size: Size {
                    width: ScaledPixels::from(width),
                    height: ScaledPixels::from(10.),
                },
            };
            let mut scene = Scene::default();
            scene.insert_primitive(Quad {
                bounds,
                content_mask: ContentMask { bounds },
                ..Default::default()
            });
            scene
        };
        let mut outer = Scene::default();
        outer.insert_alpha_mask(scene_with_quad(42.), scene_with_quad(99.));
        let mut root = Scene::default();
        root.insert_alpha_mask(outer, scene_with_quad(88.));
        assert_eq!(root.painted_contents().len(), 3);
        assert_eq!(
            root.painted_contents()
                .iter()
                .map(|s| s.quads.len())
                .sum::<usize>(),
            1
        );
    }

    #[test]
    fn empty_layers_do_not_make_a_scene_drawable() {
        let mut scene = Scene::default();
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: ScaledPixels::from(100.),
                height: ScaledPixels::from(100.),
            },
        };

        scene.push_layer(bounds);
        scene.pop_layer();

        assert_ne!(scene.len(), 0);
        assert!(scene.is_empty());
    }

    #[test]
    fn drawable_primitives_make_a_scene_non_empty() {
        let mut scene = Scene::default();
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: ScaledPixels::from(100.),
                height: ScaledPixels::from(100.),
            },
        };

        scene.insert_primitive(Quad {
            bounds,
            content_mask: ContentMask { bounds },
            ..Default::default()
        });

        assert!(!scene.is_empty());
    }

    #[test]
    fn isolated_paint_scope_index_reuses_existing_scene_arcs() {
        let mut nested = Scene::with_paint_scope(2);
        let mut content = Scene::with_paint_scope(1);
        nested.push_layer(Bounds::default());
        nested.pop_layer();
        content.insert_blend(nested, BlendMode::Lighten);
        let mut root = Scene::default();
        root.insert_alpha_mask(content, Scene::with_paint_scope(3));
        let mut scopes = FxHashMap::default();
        root.collect_paint_scopes(&mut scopes);
        assert_eq!(scopes.len(), 3);
        let PaintOperation::AlphaMask { content, mask } = &root.paint_operations[0] else { unreachable!() };
        let PaintOperation::Blend { content: nested, .. } = &content.paint_operations[0] else { unreachable!() };
        assert!(Arc::ptr_eq(&scopes[&1], content));
        assert!(Arc::ptr_eq(&scopes[&2], nested));
        assert!(Arc::ptr_eq(&scopes[&3], mask));
        let mut replayed = Scene::default();
        replayed.replay(0..root.len(), &root);
        replayed.replay(0..root.len(), &root);
        let mut reused = FxHashMap::default();
        replayed.collect_paint_scopes(&mut reused);
        assert_eq!(reused.len(), 3, "Replayed scopes share the original command storage");
        assert!(Arc::ptr_eq(&reused[&2], nested));
    }

    #[test]
    fn replay_preserves_scene_emptiness() {
        let mut source = Scene::default();
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: ScaledPixels::from(100.),
                height: ScaledPixels::from(100.),
            },
        };
        source.push_layer(bounds);
        source.pop_layer();

        let mut replayed = Scene::default();
        replayed.replay(0..source.len(), &source);

        assert!(replayed.is_empty());
    }

    #[test]
    fn balanced_replay_restores_layers_crossing_the_range_boundary() {
        let mut source = Scene::default();
        let outer_bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: ScaledPixels::from(100.),
                height: ScaledPixels::from(100.),
            },
        };
        let inner_bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: ScaledPixels::from(50.),
                height: ScaledPixels::from(50.),
            },
        };
        source.push_layer(outer_bounds);
        source.push_layer(inner_bounds);
        source.insert_primitive(Quad {
            bounds: inner_bounds,
            content_mask: ContentMask {
                bounds: inner_bounds,
            },
            ..Default::default()
        });
        source.pop_layer();
        source.pop_layer();

        let mut replayed = Scene::default();
        assert!(replayed.replay_balanced(2..3, &source).is_ok());

        assert_eq!(replayed.layer_stack.len(), 0);
        assert_eq!(replayed.paint_operations.len(), 5);
        assert!(matches!(
            replayed.paint_operations.as_slice(),
            [
                PaintOperation::StartLayer(_),
                PaintOperation::StartLayer(_),
                PaintOperation::Primitive(_),
                PaintOperation::EndLayer,
                PaintOperation::EndLayer
            ]
        ));
    }

    #[test]
    fn balanced_replay_rejects_invalid_ranges() {
        let source = Scene::default();
        let mut replayed = Scene::default();
        let start = 1;
        let end = 0;

        assert!(replayed.replay_balanced(start..end, &source).is_err());
        assert!(replayed.replay_balanced(0..1, &source).is_err());
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
#[cfg_attr(
    all(
        any(target_os = "linux", target_os = "freebsd"),
        not(any(feature = "x11", feature = "wayland"))
    ),
    allow(dead_code)
)]
pub(crate) enum PrimitiveKind {
    Shadow,
    #[default]
    Quad,
    Path,
    Underline,
    MonochromeSprite,
    SubpixelSprite,
    PolychromeSprite,
    Surface,
}

pub(crate) enum PaintOperation {
    Primitive(Primitive),
    AxisPrimitive(Primitive, Point<f32>),
    BackdropBlur(BackdropBlur),
    AxisBackdropBlur(BackdropBlur, Point<f32>),
    AlphaMask {
        content: Arc<Scene>,
        mask: Arc<Scene>,
    },
    Blend {
        content: Arc<Scene>,
        mode: BlendMode,
    },
    StartLayer(Bounds<ScaledPixels>),
    EndLayer,
}

#[derive(Clone)]
#[expect(missing_docs)]
pub enum Primitive {
    Shadow(Shadow),
    Quad(Quad),
    Path(Path<ScaledPixels>),
    Underline(Underline),
    MonochromeSprite(MonochromeSprite),
    SubpixelSprite(SubpixelSprite),
    PolychromeSprite(PolychromeSprite),
    Surface(PaintSurface),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ElementScale {
    pub(crate) factor: Point<f32>,
    pub(crate) offset: Point<Pixels>,
}

impl ElementScale {
    pub(crate) const IDENTITY: Self = Self {
        factor: AXIS_IDENTITY,
        offset: Point {
            x: Pixels::ZERO,
            y: Pixels::ZERO,
        },
    };

    pub(crate) fn uniform_factor(self) -> Option<f32> {
        (self.factor.x == self.factor.y).then_some(self.factor.x)
    }
    // Anisotropic shape lengths stay local; renderers consume their separate axes.
    pub(crate) fn shape_length_factor(self) -> f32 {
        match self.uniform_factor() { Some(factor) => factor, None => 1. }
    }
    pub(crate) fn shape_axes(self) -> Point<f32> {
        if self.uniform_factor().is_some() { AXIS_IDENTITY } else { self.factor }
    }
    pub(crate) fn bounds(self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(
            point(bounds.origin.x * self.factor.x, bounds.origin.y * self.factor.y) + self.offset,
            crate::size(bounds.size.width * self.factor.x, bounds.size.height * self.factor.y),
        )
    }

    fn scaled_point(self, point: Point<ScaledPixels>, device_scale: f32) -> Point<ScaledPixels> {
        Point { x: ScaledPixels(point.x.0 * self.factor.x), y: ScaledPixels(point.y.0 * self.factor.y) } + self.offset.scale(device_scale)
    }

    pub(crate) fn blur(self, blur: &mut BackdropBlur, device_scale: f32) {
        self.scale_bounds(&mut blur.bounds, device_scale);
        let length_factor = self.shape_length_factor();
        blur.blur_radius.0 *= length_factor;
        blur.corner_radii = blur
            .corner_radii
            .map(|value| ScaledPixels(value.0 * length_factor));
    }

    pub(crate) fn scale_bounds(self, bounds: &mut Bounds<ScaledPixels>, device_scale: f32) {
        bounds.origin = self.scaled_point(bounds.origin, device_scale);
        bounds.size = crate::size(ScaledPixels(bounds.size.width.0 * self.factor.x), ScaledPixels(bounds.size.height.0 * self.factor.y));
    }

    pub(crate) fn primitive(self, primitive: &mut Primitive, device_scale: f32) {
        let length_factor = self.shape_length_factor();
        let length = |value: &ScaledPixels| ScaledPixels(value.0 * length_factor);
        match primitive {
            Primitive::Quad(quad) => {
                self.scale_bounds(&mut quad.bounds, device_scale);
                quad.corner_radii = quad.corner_radii.map(length);
                quad.border_widths = quad.border_widths.map(length);
            }
            Primitive::Shadow(shadow) => {
                self.scale_bounds(&mut shadow.bounds, device_scale);
                self.scale_bounds(&mut shadow.element_bounds, device_scale);
                shadow.blur_radius = length(&shadow.blur_radius);
                shadow.corner_radii = shadow.corner_radii.map(length);
                shadow.element_corner_radii = shadow.element_corner_radii.map(length);
            }
            Primitive::Underline(underline) => {
                self.scale_bounds(&mut underline.bounds, device_scale);
                underline.thickness = length(&underline.thickness);
            }
            Primitive::Path(path) => {
                self.scale_bounds(&mut path.bounds, device_scale);
                for vertex in &mut path.vertices {
                    vertex.xy_position = self.scaled_point(vertex.xy_position, device_scale);
                }
            }
            Primitive::MonochromeSprite(sprite) => {
                self.scale_bounds(&mut sprite.bounds, device_scale);
                self.rebase_sprite(&mut sprite.transformation, device_scale);
            }
            Primitive::SubpixelSprite(sprite) => {
                self.scale_bounds(&mut sprite.bounds, device_scale);
                self.rebase_sprite(&mut sprite.transformation, device_scale);
            }
            Primitive::PolychromeSprite(sprite) => {
                self.scale_bounds(&mut sprite.bounds, device_scale);
                sprite.corner_radii = sprite.corner_radii.map(length);
            }
            Primitive::Surface(surface) => self.scale_bounds(&mut surface.bounds, device_scale),
        }
    }

    fn rebase_sprite(self, matrix: &mut TransformationMatrix, device_scale: f32) {
        let offset = self.offset.scale(device_scale);
        let x = offset.x.0;
        let y = offset.y.0;
        if self.factor.x == 0. || self.factor.y == 0. { return; }
        let mut rotation = matrix.rotation_scale;
        rotation[0][1] *= self.factor.x / self.factor.y;
        rotation[1][0] *= self.factor.y / self.factor.x;
        matrix.rotation_scale = rotation;
        matrix.translation = [
            matrix.translation[0] * self.factor.x + x - rotation[0][0] * x - rotation[0][1] * y,
            matrix.translation[1] * self.factor.y + y - rotation[1][0] * x - rotation[1][1] * y,
        ];
    }
}

#[expect(missing_docs)]
impl Primitive {
    pub fn bounds(&self) -> &Bounds<ScaledPixels> {
        match self {
            Primitive::Shadow(shadow) => &shadow.bounds,
            Primitive::Quad(quad) => &quad.bounds,
            Primitive::Path(path) => &path.bounds,
            Primitive::Underline(underline) => &underline.bounds,
            Primitive::MonochromeSprite(sprite) => &sprite.bounds,
            Primitive::SubpixelSprite(sprite) => &sprite.bounds,
            Primitive::PolychromeSprite(sprite) => &sprite.bounds,
            Primitive::Surface(surface) => &surface.bounds,
        }
    }

    pub fn content_mask(&self) -> &ContentMask<ScaledPixels> {
        match self {
            Primitive::Shadow(shadow) => &shadow.content_mask,
            Primitive::Quad(quad) => &quad.content_mask,
            Primitive::Path(path) => &path.content_mask,
            Primitive::Underline(underline) => &underline.content_mask,
            Primitive::MonochromeSprite(sprite) => &sprite.content_mask,
            Primitive::SubpixelSprite(sprite) => &sprite.content_mask,
            Primitive::PolychromeSprite(sprite) => &sprite.content_mask,
            Primitive::Surface(surface) => &surface.content_mask,
        }
    }
}

#[cfg_attr(
    all(
        any(target_os = "linux", target_os = "freebsd"),
        not(any(feature = "x11", feature = "wayland"))
    ),
    allow(dead_code)
)]
struct BatchIterator<'a> {
    shadows_start: usize,
    shadows_iter: Peekable<slice::Iter<'a, Shadow>>,
    quads_start: usize,
    quads_iter: Peekable<slice::Iter<'a, Quad>>,
    paths_start: usize,
    paths_iter: Peekable<slice::Iter<'a, Path<ScaledPixels>>>,
    underlines_start: usize,
    underlines_iter: Peekable<slice::Iter<'a, Underline>>,
    monochrome_sprites_start: usize,
    monochrome_sprites_iter: Peekable<slice::Iter<'a, MonochromeSprite>>,
    subpixel_sprites_start: usize,
    subpixel_sprites_iter: Peekable<slice::Iter<'a, SubpixelSprite>>,
    polychrome_sprites_start: usize,
    polychrome_sprites_iter: Peekable<slice::Iter<'a, PolychromeSprite>>,
    surfaces_start: usize,
    surfaces_iter: Peekable<slice::Iter<'a, PaintSurface>>,
}

impl<'a> Iterator for BatchIterator<'a> {
    type Item = PrimitiveBatch;

    fn next(&mut self) -> Option<Self::Item> {
        let mut orders_and_kinds = [
            (
                self.shadows_iter.peek().map(|s| s.order),
                PrimitiveKind::Shadow,
            ),
            (self.quads_iter.peek().map(|q| q.order), PrimitiveKind::Quad),
            (self.paths_iter.peek().map(|q| q.order), PrimitiveKind::Path),
            (
                self.underlines_iter.peek().map(|u| u.order),
                PrimitiveKind::Underline,
            ),
            (
                self.monochrome_sprites_iter.peek().map(|s| s.order),
                PrimitiveKind::MonochromeSprite,
            ),
            (
                self.subpixel_sprites_iter.peek().map(|s| s.order),
                PrimitiveKind::SubpixelSprite,
            ),
            (
                self.polychrome_sprites_iter.peek().map(|s| s.order),
                PrimitiveKind::PolychromeSprite,
            ),
            (
                self.surfaces_iter.peek().map(|s| s.order),
                PrimitiveKind::Surface,
            ),
        ];
        orders_and_kinds.sort_by_key(|(order, kind)| (order.unwrap_or(u32::MAX), *kind));

        let first = orders_and_kinds[0];
        let second = orders_and_kinds[1];
        let (batch_kind, max_order_and_kind) = if first.0.is_some() {
            (first.1, (second.0.unwrap_or(u32::MAX), second.1))
        } else {
            return None;
        };

        match batch_kind {
            PrimitiveKind::Shadow => {
                let shadows_start = self.shadows_start;
                let mut shadows_end = shadows_start + 1;
                self.shadows_iter.next();
                while self
                    .shadows_iter
                    .next_if(|shadow| (shadow.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    shadows_end += 1;
                }
                self.shadows_start = shadows_end;
                Some(PrimitiveBatch::Shadows(shadows_start..shadows_end))
            }
            PrimitiveKind::Quad => {
                let quads_start = self.quads_start;
                let mut quads_end = quads_start + 1;
                self.quads_iter.next();
                while self
                    .quads_iter
                    .next_if(|quad| (quad.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    quads_end += 1;
                }
                self.quads_start = quads_end;
                Some(PrimitiveBatch::Quads(quads_start..quads_end))
            }
            PrimitiveKind::Path => {
                let paths_start = self.paths_start;
                let mut paths_end = paths_start + 1;
                self.paths_iter.next();
                while self
                    .paths_iter
                    .next_if(|path| (path.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    paths_end += 1;
                }
                self.paths_start = paths_end;
                Some(PrimitiveBatch::Paths(paths_start..paths_end))
            }
            PrimitiveKind::Underline => {
                let underlines_start = self.underlines_start;
                let mut underlines_end = underlines_start + 1;
                self.underlines_iter.next();
                while self
                    .underlines_iter
                    .next_if(|underline| (underline.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    underlines_end += 1;
                }
                self.underlines_start = underlines_end;
                Some(PrimitiveBatch::Underlines(underlines_start..underlines_end))
            }
            PrimitiveKind::MonochromeSprite => {
                let texture_id = self.monochrome_sprites_iter.peek().unwrap().tile.texture_id;
                let sprites_start = self.monochrome_sprites_start;
                let mut sprites_end = sprites_start + 1;
                self.monochrome_sprites_iter.next();
                while self
                    .monochrome_sprites_iter
                    .next_if(|sprite| {
                        (sprite.order, batch_kind) < max_order_and_kind
                            && sprite.tile.texture_id == texture_id
                    })
                    .is_some()
                {
                    sprites_end += 1;
                }
                self.monochrome_sprites_start = sprites_end;
                Some(PrimitiveBatch::MonochromeSprites {
                    texture_id,
                    range: sprites_start..sprites_end,
                })
            }
            PrimitiveKind::SubpixelSprite => {
                let texture_id = self.subpixel_sprites_iter.peek().unwrap().tile.texture_id;
                let sprites_start = self.subpixel_sprites_start;
                let mut sprites_end = sprites_start + 1;
                self.subpixel_sprites_iter.next();
                while self
                    .subpixel_sprites_iter
                    .next_if(|sprite| {
                        (sprite.order, batch_kind) < max_order_and_kind
                            && sprite.tile.texture_id == texture_id
                    })
                    .is_some()
                {
                    sprites_end += 1;
                }
                self.subpixel_sprites_start = sprites_end;
                Some(PrimitiveBatch::SubpixelSprites {
                    texture_id,
                    range: sprites_start..sprites_end,
                })
            }
            PrimitiveKind::PolychromeSprite => {
                let texture_id = self.polychrome_sprites_iter.peek().unwrap().tile.texture_id;
                let sprites_start = self.polychrome_sprites_start;
                let mut sprites_end = sprites_start + 1;
                self.polychrome_sprites_iter.next();
                while self
                    .polychrome_sprites_iter
                    .next_if(|sprite| {
                        (sprite.order, batch_kind) < max_order_and_kind
                            && sprite.tile.texture_id == texture_id
                    })
                    .is_some()
                {
                    sprites_end += 1;
                }
                self.polychrome_sprites_start = sprites_end;
                Some(PrimitiveBatch::PolychromeSprites {
                    texture_id,
                    range: sprites_start..sprites_end,
                })
            }
            PrimitiveKind::Surface => {
                let surfaces_start = self.surfaces_start;
                let mut surfaces_end = surfaces_start + 1;
                self.surfaces_iter.next();
                while self
                    .surfaces_iter
                    .next_if(|surface| (surface.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    surfaces_end += 1;
                }
                self.surfaces_start = surfaces_end;
                Some(PrimitiveBatch::Surfaces(surfaces_start..surfaces_end))
            }
        }
    }
}

#[derive(Debug)]
#[cfg_attr(
    all(
        any(target_os = "linux", target_os = "freebsd"),
        not(any(feature = "x11", feature = "wayland"))
    ),
    allow(dead_code)
)]
#[allow(missing_docs)]
pub enum PrimitiveBatch {
    Shadows(Range<usize>),
    Quads(Range<usize>),
    Paths(Range<usize>),
    Underlines(Range<usize>),
    MonochromeSprites {
        texture_id: AtlasTextureId,
        range: Range<usize>,
    },
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    SubpixelSprites {
        texture_id: AtlasTextureId,
        range: Range<usize>,
    },
    PolychromeSprites {
        texture_id: AtlasTextureId,
        range: Range<usize>,
    },
    Surfaces(Range<usize>),
}

impl PrimitiveBatch {
    #[expect(missing_docs)]
    pub fn label(&self) -> String {
        match self {
            Self::Shadows(range) => format!("shadows ({})", range.len()),
            Self::Quads(range) => format!("quads ({})", range.len()),
            Self::Paths(range) => format!("paths ({})", range.len()),
            Self::Underlines(range) => format!("underlines ({})", range.len()),
            Self::MonochromeSprites { texture_id, range } => {
                format!(
                    "monochrome sprites ({}) on atlas {}",
                    range.len(),
                    texture_id.index
                )
            }
            Self::SubpixelSprites { texture_id, range } => {
                format!(
                    "subpixel sprites ({}) on atlas {}",
                    range.len(),
                    texture_id.index
                )
            }
            Self::PolychromeSprites { texture_id, range } => {
                format!(
                    "polychrome sprites ({}) on atlas {}",
                    range.len(),
                    texture_id.index
                )
            }
            Self::Surfaces(range) => format!("surfaces ({})", range.len()),
        }
    }
}

/// The box to which an element's background is clipped.
#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[repr(C)]
pub enum BackgroundClip {
    /// Paint underneath the border as well as the padding and content.
    #[default]
    BorderBox = 0,
    /// Leave the border area clear, preserving the border-box gradient origin.
    PaddingBox = 1,
}

#[derive(Default, Debug, Copy, Clone)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Quad {
    pub order: DrawOrder,
    pub border_style: BorderStyle,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub background: Background,
    pub border_color: Hsla,
    pub corner_radii: Corners<ScaledPixels>,
    pub border_widths: Edges<ScaledPixels>,
    pub background_clip: BackgroundClip,
    pub pad: [u32; 3],
}

impl From<Quad> for Primitive {
    fn from(quad: Quad) -> Self {
        Primitive::Quad(quad)
    }
}

#[derive(Debug, Copy, Clone)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Underline {
    pub order: DrawOrder,
    pub pad: u32, // align to 8 bytes
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub thickness: ScaledPixels,
    pub wavy: PaddedBool32,
}

impl From<Underline> for Primitive {
    fn from(underline: Underline) -> Self {
        Primitive::Underline(underline)
    }
}

/// A within-window backdrop blur region: the renderer snapshots everything
/// painted below this order and paints it back gaussian-blurred inside the
/// rounded bounds (frosted-glass popovers). macOS Metal only — see
/// [`crate::Window::paint_backdrop_blur`].
#[derive(Debug, Copy, Clone)]
#[repr(C)]
#[expect(missing_docs)]
pub struct BackdropBlur {
    pub order: DrawOrder,
    pub blur_radius: ScaledPixels,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub corner_radii: Corners<ScaledPixels>,
}

#[derive(Debug, Copy, Clone)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Shadow {
    pub order: DrawOrder,
    pub blur_radius: ScaledPixels,
    pub bounds: Bounds<ScaledPixels>,
    pub corner_radii: Corners<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub element_bounds: Bounds<ScaledPixels>,
    pub element_corner_radii: Corners<ScaledPixels>,
    /// 0 = drop shadow (rendered outside the element), 1 = inset shadow (rendered inside).
    pub inset: u32,
    pub pad: u32, // align to 8 bytes
}

impl From<Shadow> for Primitive {
    fn from(shadow: Shadow) -> Self {
        Primitive::Shadow(shadow)
    }
}

/// The style of a border.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[repr(C)]
pub enum BorderStyle {
    /// A solid border.
    #[default]
    Solid = 0,
    /// A dashed border.
    Dashed = 1,
}

/// A data type representing a 2 dimensional transformation that can be applied to an element.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct TransformationMatrix {
    /// 2x2 matrix containing rotation and scale,
    /// stored row-major
    pub rotation_scale: [[f32; 2]; 2],
    /// translation vector
    pub translation: [f32; 2],
}

impl Eq for TransformationMatrix {}

impl TransformationMatrix {
    /// The unit matrix, has no effect.
    pub fn unit() -> Self {
        Self {
            rotation_scale: [[1.0, 0.0], [0.0, 1.0]],
            translation: [0.0, 0.0],
        }
    }

    /// Move the origin by a given point
    pub fn translate(mut self, point: Point<ScaledPixels>) -> Self {
        self.compose(Self {
            rotation_scale: [[1.0, 0.0], [0.0, 1.0]],
            translation: [point.x.0, point.y.0],
        })
    }

    /// Clockwise rotation in radians around the origin
    pub fn rotate(self, angle: Radians) -> Self {
        self.compose(Self {
            rotation_scale: [
                [angle.0.cos(), -angle.0.sin()],
                [angle.0.sin(), angle.0.cos()],
            ],
            translation: [0.0, 0.0],
        })
    }

    /// Scale around the origin
    pub fn scale(self, size: Size<f32>) -> Self {
        self.compose(Self {
            rotation_scale: [[size.width, 0.0], [0.0, size.height]],
            translation: [0.0, 0.0],
        })
    }

    /// Perform matrix multiplication with another transformation
    /// to produce a new transformation that is the result of
    /// applying both transformations: first, `other`, then `self`.
    #[inline]
    pub fn compose(self, other: TransformationMatrix) -> TransformationMatrix {
        if other == Self::unit() {
            return self;
        }
        // Perform matrix multiplication
        TransformationMatrix {
            rotation_scale: [
                [
                    self.rotation_scale[0][0] * other.rotation_scale[0][0]
                        + self.rotation_scale[0][1] * other.rotation_scale[1][0],
                    self.rotation_scale[0][0] * other.rotation_scale[0][1]
                        + self.rotation_scale[0][1] * other.rotation_scale[1][1],
                ],
                [
                    self.rotation_scale[1][0] * other.rotation_scale[0][0]
                        + self.rotation_scale[1][1] * other.rotation_scale[1][0],
                    self.rotation_scale[1][0] * other.rotation_scale[0][1]
                        + self.rotation_scale[1][1] * other.rotation_scale[1][1],
                ],
            ],
            translation: [
                self.translation[0]
                    + self.rotation_scale[0][0] * other.translation[0]
                    + self.rotation_scale[0][1] * other.translation[1],
                self.translation[1]
                    + self.rotation_scale[1][0] * other.translation[0]
                    + self.rotation_scale[1][1] * other.translation[1],
            ],
        }
    }

    /// Apply transformation to a point, mainly useful for debugging
    pub fn apply(&self, point: Point<Pixels>) -> Point<Pixels> {
        let input = [point.x.0, point.y.0];
        let mut output = self.translation;
        for (i, output_cell) in output.iter_mut().enumerate() {
            for (k, input_cell) in input.iter().enumerate() {
                *output_cell += self.rotation_scale[i][k] * *input_cell;
            }
        }
        Point::new(output[0].into(), output[1].into())
    }
}

impl Default for TransformationMatrix {
    fn default() -> Self {
        Self::unit()
    }
}

#[derive(Copy, Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct MonochromeSprite {
    pub order: DrawOrder,
    pub pad: u32,
    pub tile: AtlasTile,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub transformation: TransformationMatrix,
}

impl From<MonochromeSprite> for Primitive {
    fn from(sprite: MonochromeSprite) -> Self {
        Primitive::MonochromeSprite(sprite)
    }
}

#[derive(Copy, Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct SubpixelSprite {
    pub order: DrawOrder,
    pub pad: u32, // align to 8 bytes
    pub tile: AtlasTile,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub transformation: TransformationMatrix,
}

impl From<SubpixelSprite> for Primitive {
    fn from(sprite: SubpixelSprite) -> Self {
        Primitive::SubpixelSprite(sprite)
    }
}

#[derive(Copy, Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct PolychromeSprite {
    pub order: DrawOrder,
    pub pad: u32,
    pub tile: AtlasTile,
    pub grayscale: PaddedBool32,
    pub opacity: f32,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub corner_radii: Corners<ScaledPixels>,
}

impl From<PolychromeSprite> for Primitive {
    fn from(sprite: PolychromeSprite) -> Self {
        Primitive::PolychromeSprite(sprite)
    }
}

#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct PaintSurface {
    pub order: DrawOrder,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub image_buffer: objc2_core_foundation::CFRetained<objc2_core_video::CVPixelBuffer>,
}

impl From<PaintSurface> for Primitive {
    fn from(surface: PaintSurface) -> Self {
        Primitive::Surface(surface)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs)]
pub struct PathId(pub usize);

/// A line made up of a series of vertices and control points.
#[derive(Clone, Debug)]
#[expect(missing_docs)]
pub struct Path<P: Clone + Debug + Default + PartialEq> {
    pub id: PathId,
    pub order: DrawOrder,
    pub bounds: Bounds<P>,
    pub content_mask: ContentMask<P>,
    pub vertices: Vec<PathVertex<P>>,
    pub color: Background,
    start: Point<P>,
    current: Point<P>,
    contour_count: usize,
}

impl Path<Pixels> {
    /// Create a new path with the given starting point.
    pub fn new(start: Point<Pixels>) -> Self {
        Self {
            id: PathId(0),
            order: DrawOrder::default(),
            vertices: Vec::new(),
            start,
            current: start,
            bounds: Bounds {
                origin: start,
                size: Default::default(),
            },
            content_mask: Default::default(),
            color: Default::default(),
            contour_count: 0,
        }
    }

    /// Scale this path by the given factor.
    pub fn scale(&self, factor: f32) -> Path<ScaledPixels> {
        Path {
            id: self.id,
            order: self.order,
            bounds: self.bounds.scale(factor),
            content_mask: self.content_mask.scale(factor),
            vertices: self
                .vertices
                .iter()
                .map(|vertex| vertex.scale(factor))
                .collect(),
            start: self.start.map(|start| start.scale(factor)),
            current: self.current.scale(factor),
            contour_count: self.contour_count,
            color: self.color,
        }
    }

    /// Move the start, current point to the given point.
    pub fn move_to(&mut self, to: Point<Pixels>) {
        self.contour_count += 1;
        self.start = to;
        self.current = to;
    }

    /// Draw a straight line from the current point to the given point.
    pub fn line_to(&mut self, to: Point<Pixels>) {
        self.contour_count += 1;
        if self.contour_count > 1 {
            self.push_triangle(
                (self.start, self.current, to),
                (point(0., 1.), point(0., 1.), point(0., 1.)),
            );
        }
        self.current = to;
    }

    /// Draw a curve from the current point to the given point, using the given control point.
    pub fn curve_to(&mut self, to: Point<Pixels>, ctrl: Point<Pixels>) {
        self.contour_count += 1;
        if self.contour_count > 1 {
            self.push_triangle(
                (self.start, self.current, to),
                (point(0., 1.), point(0., 1.), point(0., 1.)),
            );
        }

        self.push_triangle(
            (self.current, ctrl, to),
            (point(0., 0.), point(0.5, 0.), point(1., 1.)),
        );
        self.current = to;
    }

    /// Push a triangle to the Path.
    pub fn push_triangle(
        &mut self,
        xy: (Point<Pixels>, Point<Pixels>, Point<Pixels>),
        st: (Point<f32>, Point<f32>, Point<f32>),
    ) {
        self.bounds = self
            .bounds
            .union(&Bounds {
                origin: xy.0,
                size: Default::default(),
            })
            .union(&Bounds {
                origin: xy.1,
                size: Default::default(),
            })
            .union(&Bounds {
                origin: xy.2,
                size: Default::default(),
            });

        self.vertices.push(PathVertex {
            xy_position: xy.0,
            st_position: st.0,
            content_mask: Default::default(),
        });
        self.vertices.push(PathVertex {
            xy_position: xy.1,
            st_position: st.1,
            content_mask: Default::default(),
        });
        self.vertices.push(PathVertex {
            xy_position: xy.2,
            st_position: st.2,
            content_mask: Default::default(),
        });
    }
}

impl<T> Path<T>
where
    T: Clone + Debug + Default + PartialEq + PartialOrd + Add<T, Output = T> + Sub<Output = T>,
{
    #[allow(unused)]
    #[expect(missing_docs)]
    pub fn clipped_bounds(&self) -> Bounds<T> {
        self.bounds.intersect(&self.content_mask.bounds)
    }
}

impl From<Path<ScaledPixels>> for Primitive {
    fn from(path: Path<ScaledPixels>) -> Self {
        Primitive::Path(path)
    }
}

#[derive(Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct PathVertex<P: Clone + Debug + Default + PartialEq> {
    pub xy_position: Point<P>,
    pub st_position: Point<f32>,
    pub content_mask: ContentMask<P>,
}

#[expect(missing_docs)]
impl PathVertex<Pixels> {
    pub fn scale(&self, factor: f32) -> PathVertex<ScaledPixels> {
        PathVertex {
            xy_position: self.xy_position.scale(factor),
            st_position: self.st_position,
            content_mask: self.content_mask.scale(factor),
        }
    }
}

#[cfg(test)]
mod axis_metadata_tests {
    use super::*;
    #[test]
    fn axis_metadata_follows_stable_sort_retained_replay_and_clear() {
        let bounds = Bounds::new(point(ScaledPixels(0.), ScaledPixels(0.)), crate::size(ScaledPixels(40.), ScaledPixels(40.)));
        let quad = Quad { bounds, content_mask: ContentMask { bounds }, ..Default::default() };
        let mut source = Scene::default();
        source.insert_primitive(quad);
        assert!(source.quads_axis_scales().is_empty(), "Uniform scenes allocate no axis metadata");
        source.insert_primitive_with_axis(Primitive::Quad(quad), point(2., 0.5));
        source.insert_primitive(quad);
        assert_eq!(source.quads_axis_scales(), &[point(1., 1.), point(2., 0.5), point(1., 1.)]);
        source.finish();
        let mut replay = Scene::default();
        replay.replay_balanced(0..source.len(), &source).unwrap();
        replay.finish();
        assert_eq!(replay.quads_axis_scales(), source.quads_axis_scales());
        assert_eq!(replay.quads.iter().map(|quad| quad.order).collect::<Vec<_>>(),
            source.quads.iter().map(|quad| quad.order).collect::<Vec<_>>());
        replay.clear();
        replay.insert_primitive(quad);
        assert!(replay.quads_axis_scales().is_empty());
    }
}
