use crate::{
    AssetSource, DevicePixels, IsZero, RenderImage, Result, SharedString, Size,
    swap_rgba_pa_to_bgra,
};
use image::Frame;
use resvg::tiny_skia::Pixmap;
use smallvec::SmallVec;
use std::{
    hash::Hash,
    sync::{Arc, LazyLock, OnceLock},
};

#[cfg(target_os = "macos")]
const EMOJI_FONT_FAMILIES: &[&str] = &["Apple Color Emoji", ".AppleColorEmojiUI"];

#[cfg(target_os = "windows")]
const EMOJI_FONT_FAMILIES: &[&str] = &["Segoe UI Emoji", "Segoe UI Symbol"];

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
const EMOJI_FONT_FAMILIES: &[&str] = &[
    "Noto Color Emoji",
    "Emoji One",
    "Twitter Color Emoji",
    "JoyPixels",
];

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd",
)))]
const EMOJI_FONT_FAMILIES: &[&str] = &[];

fn is_emoji_presentation(c: char) -> bool {
    static EMOJI_PRESENTATION_REGEX: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new("\\p{Emoji_Presentation}").unwrap());
    let mut buf = [0u8; 4];
    EMOJI_PRESENTATION_REGEX.is_match(c.encode_utf8(&mut buf))
}

fn font_has_char(db: &usvg::fontdb::Database, id: usvg::fontdb::ID, ch: char) -> bool {
    db.with_face_data(id, |font_data, face_index| {
        ttf_parser::Face::parse(font_data, face_index)
            .ok()
            .and_then(|face| face.glyph_index(ch))
            .is_some()
    })
    .unwrap_or(false)
}

fn select_emoji_font(
    ch: char,
    fonts: &[usvg::fontdb::ID],
    db: &usvg::fontdb::Database,
    families: &[&str],
) -> Option<usvg::fontdb::ID> {
    for family_name in families {
        let query = usvg::fontdb::Query {
            families: &[usvg::fontdb::Family::Name(family_name)],
            weight: usvg::fontdb::Weight(400),
            stretch: usvg::fontdb::Stretch::Normal,
            style: usvg::fontdb::Style::Normal,
        };

        let Some(id) = db.query(&query) else {
            continue;
        };

        if fonts.contains(&id) || !font_has_char(db, id, ch) {
            continue;
        }

        return Some(id);
    }

    None
}

/// When rendering SVGs, we render them at twice the size to get a higher-quality result.
pub const SMOOTH_SVG_SCALE_FACTOR: f32 = 2.;

/// A finite, nonnegative stroke width in SVG viewBox units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgStrokeWidth(f32);

impl SvgStrokeWidth {
    /// Validates a width and canonicalizes zero for stable cache hashing.
    pub fn new(width: f32) -> Self {
        assert!(
            width.is_finite() && width >= 0.,
            "SVG stroke width must be finite and nonnegative: {width}"
        );
        Self(if width == 0. { 0. } else { width })
    }
}
impl Eq for SvgStrokeWidth {}
impl Hash for SvgStrokeWidth {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

#[derive(Clone, PartialEq, Hash, Eq)]
#[expect(missing_docs)]
pub struct RenderSvgParams {
    pub path: SharedString,
    pub size: Size<DevicePixels>,
    pub stroke_width: Option<SvgStrokeWidth>,
}

#[derive(Clone)]
/// A struct holding everything necessary to render SVGs.
pub struct SvgRenderer {
    asset_source: Arc<dyn AssetSource>,
    usvg_options: Arc<usvg::Options<'static>>,
    stroke_documents: Arc<parking_lot::Mutex<Vec<(SharedString, Arc<StrokeSvg>)>>>,
}

/// A parsed SVG document that can be rasterized at any scale.
///
/// Produced by [`SvgRenderer::parse_svg`] and rasterized by
/// [`SvgRenderer::render_parsed`]. Parsing resolves fonts and converts text
/// to paths, so callers that need to rasterize the same SVG at multiple
/// scales should retain this value to avoid re-paying the parse cost.
pub struct ParsedSvg(usvg::Tree);

/// The size in which to rasterize the SVG.
#[derive(Clone, Copy)]
pub enum SvgSize {
    /// A width in device pixels. The SVG retains its aspect ratio.
    Size(Size<DevicePixels>),
    /// An exact width and height in device pixels.
    ExactSize(Size<DevicePixels>),
    /// A logical scaling factor to apply to the size provided by the SVG.
    ScaleFactor(f32),
}

impl From<f32> for SvgSize {
    fn from(scale_factor: f32) -> Self {
        Self::ScaleFactor(scale_factor)
    }
}

impl SvgRenderer {
    /// Creates a new SVG renderer with the provided asset source.
    pub fn new(asset_source: Arc<dyn AssetSource>) -> Self {
        static SYSTEM_FONT_DB: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        });

        // Build the enriched font DB lazily on first SVG render rather than
        // eagerly at construction time. This avoids the expensive deep-clone
        // of the system font database for code paths that never render SVGs
        // (e.g. tests).
        let enriched_fontdb: Arc<OnceLock<Arc<usvg::fontdb::Database>>> = Arc::new(OnceLock::new());

        let default_font_resolver = usvg::FontResolver::default_font_selector();
        let font_resolver = Box::new({
            let asset_source = asset_source.clone();
            move |font: &usvg::Font, db: &mut Arc<usvg::fontdb::Database>| {
                if db.is_empty() {
                    let fontdb = enriched_fontdb.get_or_init(|| {
                        let mut db = (**SYSTEM_FONT_DB).clone();
                        load_bundled_fonts(&*asset_source, &mut db);
                        fix_generic_font_families(&mut db);
                        Arc::new(db)
                    });
                    *db = fontdb.clone();
                }
                if let Some(id) = default_font_resolver(font, db) {
                    return Some(id);
                }
                // fontdb doesn't recognize CSS system font keywords like "system-ui"
                // or "ui-sans-serif", so fall back to sans-serif before any face.
                let sans_query = usvg::fontdb::Query {
                    families: &[usvg::fontdb::Family::SansSerif],
                    ..Default::default()
                };
                db.query(&sans_query)
                    .or_else(|| db.faces().next().map(|f| f.id))
            }
        });
        let default_fallback_selection = usvg::FontResolver::default_fallback_selector();
        let fallback_selection = Box::new(
            move |ch: char, fonts: &[usvg::fontdb::ID], db: &mut Arc<usvg::fontdb::Database>| {
                if is_emoji_presentation(ch) {
                    if let Some(id) = select_emoji_font(ch, fonts, db.as_ref(), EMOJI_FONT_FAMILIES)
                    {
                        return Some(id);
                    }
                }

                default_fallback_selection(ch, fonts, db)
            },
        );
        let options = usvg::Options {
            font_resolver: usvg::FontResolver {
                select_font: font_resolver,
                select_fallback: fallback_selection,
            },
            ..Default::default()
        };
        Self {
            asset_source,
            usvg_options: Arc::new(options),
            stroke_documents: Arc::new(parking_lot::Mutex::new(Vec::new())),
        }
    }

    /// Parses SVG data into a [`ParsedSvg`] that can be rasterized at any scale.
    pub fn parse_svg(&self, bytes: &[u8]) -> Result<ParsedSvg, usvg::Error> {
        usvg::Tree::from_data(bytes, &self.usvg_options).map(ParsedSvg)
    }

    /// Rasterizes a previously parsed SVG into an image buffer.
    pub fn render_parsed(
        &self,
        svg: &ParsedSvg,
        size: impl Into<SvgSize>,
    ) -> Result<Arc<RenderImage>, usvg::Error> {
        let (size, image_scale_factor) = match size.into() {
            SvgSize::Size(size) => (SvgSize::Size(size), 1.0),
            SvgSize::ExactSize(size) => (SvgSize::ExactSize(size), 1.0),
            SvgSize::ScaleFactor(scale_factor) => (
                SvgSize::ScaleFactor(scale_factor * SMOOTH_SVG_SCALE_FACTOR),
                SMOOTH_SVG_SCALE_FACTOR,
            ),
        };
        let pixmap = rasterize_tree(&svg.0, size)?;
        let mut buffer =
            image::ImageBuffer::from_raw(pixmap.width(), pixmap.height(), pixmap.take()).unwrap();

        for pixel in buffer.chunks_exact_mut(4) {
            swap_rgba_pa_to_bgra(pixel);
        }

        let mut image = RenderImage::new(SmallVec::from_const([Frame::new(buffer)]));
        image.scale_factor = image_scale_factor;
        Ok(Arc::new(image))
    }

    /// Renders the given bytes into an image buffer.
    pub fn render_single_frame(
        &self,
        bytes: &[u8],
        scale_factor: f32,
    ) -> Result<Arc<RenderImage>, usvg::Error> {
        let svg = self.parse_svg(bytes)?;
        self.render_parsed(&svg, scale_factor)
    }

    pub(crate) fn render_alpha_mask(
        &self,
        params: &RenderSvgParams,
        bytes: Option<&[u8]>,
    ) -> Result<Option<(Size<DevicePixels>, Vec<u8>)>> {
        anyhow::ensure!(!params.size.is_zero(), "can't render at a zero size");

        let render_pixmap = |bytes| {
            let pixmap = match params.stroke_width {
                Some(width) => {
                    let options = self.stroke_options(width.0);
                    let tree = usvg::Tree::from_data(bytes, &options)?;
                    rasterize_tree(&tree, SvgSize::Size(params.size))?
                }
                None => self.render_pixmap(bytes, SvgSize::Size(params.size))?,
            };

            // Convert the pixmap's pixels into an alpha mask.
            let size = Size::new(
                DevicePixels(pixmap.width() as i32),
                DevicePixels(pixmap.height() as i32),
            );
            let alpha_mask = pixmap
                .pixels()
                .iter()
                .map(|p| p.alpha())
                .collect::<Vec<_>>();

            Ok(Some((size, alpha_mask)))
        };

        if let Some(bytes) = bytes {
            render_pixmap(bytes)
        } else if let Some(bytes) = self.asset_source.load(&params.path)? {
            render_pixmap(&bytes)
        } else {
            Ok(None)
        }
    }

    pub(crate) fn stroke_document(
        &self,
        path: &SharedString,
        bytes: Option<&[u8]>,
    ) -> Result<Arc<StrokeSvg>> {
        if let Some((_, document)) = self
            .stroke_documents
            .lock()
            .iter()
            .find(|(key, _)| key == path)
        {
            return Ok(document.clone());
        }
        let loaded;
        let bytes = match bytes {
            Some(bytes) => bytes,
            None => {
                loaded = self.asset_source.load(path)?.ok_or_else(|| {
                    anyhow::anyhow!("SVG stroke_progress asset not found: {path}")
                })?;
                loaded.as_ref()
            }
        };
        let parsed = self.parse_svg(bytes).map_err(|error| {
            anyhow::anyhow!("SVG stroke_progress parse failed for {path}: {error}")
        })?;
        let document = Arc::new(StrokeSvg::from_tree(&parsed.0).map_err(|error| {
            anyhow::anyhow!("SVG stroke_progress unsupported asset {path}: {error}")
        })?);
        let mut cache = self.stroke_documents.lock();
        if let Some((_, existing)) = cache.iter().find(|(key, _)| key == path) {
            return Ok(existing.clone());
        }
        if cache.len() == 64 {
            cache.remove(0);
        }
        cache.push((path.clone(), document.clone()));
        Ok(document)
    }

    fn stroke_options(&self, width: f32) -> usvg::Options<'_> {
        let options = &*self.usvg_options;
        usvg::Options {
            resources_dir: options.resources_dir.clone(),
            dpi: options.dpi,
            font_family: options.font_family.clone(),
            font_size: options.font_size,
            languages: options.languages.clone(),
            shape_rendering: options.shape_rendering,
            text_rendering: options.text_rendering,
            image_rendering: options.image_rendering,
            default_size: options.default_size,
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(move |mime, data, opts| {
                    (options.image_href_resolver.resolve_data)(mime, data, opts)
                }),
                resolve_string: Box::new(move |href, opts| {
                    (options.image_href_resolver.resolve_string)(href, opts)
                }),
            },
            font_resolver: usvg::FontResolver {
                select_font: Box::new(move |font, db| {
                    (options.font_resolver.select_font)(font, db)
                }),
                select_fallback: Box::new(move |ch, fonts, db| {
                    (options.font_resolver.select_fallback)(ch, fonts, db)
                }),
            },
            fontdb: options.fontdb.clone(),
            style_sheet: Some(format!(
                "* {{ stroke-width: {width} !important; }}\n{}",
                options.style_sheet.as_deref().unwrap_or("")
            )),
        }
    }

    fn render_pixmap(&self, bytes: &[u8], size: SvgSize) -> Result<Pixmap, usvg::Error> {
        let tree = usvg::Tree::from_data(bytes, &self.usvg_options)?;
        rasterize_tree(&tree, size)
    }
}

fn rasterize_tree(tree: &usvg::Tree, size: SvgSize) -> Result<Pixmap, usvg::Error> {
    // Cap the size of the rendered pixmap to avoid texture allocation panics
    // Related issue: #56466
    const MAX_SIZE: f32 = 8192.0;

    let svg_size = tree.size();
    let (mut width, mut height) = match size {
        SvgSize::Size(size) => {
            let scale = i32::from(size.width) as f32 / svg_size.width();
            (svg_size.width() * scale, svg_size.height() * scale)
        }
        SvgSize::ExactSize(size) => (i32::from(size.width) as f32, i32::from(size.height) as f32),
        SvgSize::ScaleFactor(scale) => (svg_size.width() * scale, svg_size.height() * scale),
    };

    if width > MAX_SIZE {
        log::warn!("Attempted to render pixmap where width ({width}) > MAX_SIZE ({MAX_SIZE})");
    }
    if height > MAX_SIZE {
        log::warn!("Attempted to render pixmap where height ({height}) > MAX_SIZE ({MAX_SIZE})");
    }
    let scale = (MAX_SIZE / width).min(MAX_SIZE / height).min(1.0);
    width *= scale;
    height *= scale;

    // Render the SVG to a pixmap with the specified width and height.
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width as u32, height as u32)
        .ok_or(usvg::Error::InvalidSize)?;

    let transform = resvg::tiny_skia::Transform::from_scale(
        width / svg_size.width(),
        height / svg_size.height(),
    );

    resvg::render(tree, transform, &mut pixmap.as_mut());

    Ok(pixmap)
}

fn load_bundled_fonts(asset_source: &dyn AssetSource, db: &mut usvg::fontdb::Database) {
    let font_paths = [
        "fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf",
        "fonts/lilex/Lilex-Regular.ttf",
    ];
    for path in font_paths {
        match asset_source.load(path) {
            Ok(Some(data)) => db.load_font_data(data.into_owned()),
            Ok(None) => log::warn!("Bundled font not found: {path}"),
            Err(error) => log::warn!("Failed to load bundled font {path}: {error}"),
        }
    }
}

// fontdb defaults generic families to Microsoft fonts ("Arial", "Times New Roman")
// which aren't installed on most Linux systems. fontconfig normally overrides these,
// but when it fails the defaults remain and all generic family queries return None.
fn fix_generic_font_families(db: &mut usvg::fontdb::Database) {
    use usvg::fontdb::{Family, Query};

    let families_and_fallbacks: &[(Family<'_>, &str)] = &[
        (Family::SansSerif, "IBM Plex Sans"),
        // No serif font bundled; use sans-serif as best available fallback.
        (Family::Serif, "IBM Plex Sans"),
        (Family::Monospace, "Lilex"),
        (Family::Cursive, "IBM Plex Sans"),
        (Family::Fantasy, "IBM Plex Sans"),
    ];

    for (family, fallback_name) in families_and_fallbacks {
        let query = Query {
            families: &[*family],
            ..Default::default()
        };
        if db.query(&query).is_none() {
            match family {
                Family::SansSerif => db.set_sans_serif_family(*fallback_name),
                Family::Serif => db.set_serif_family(*fallback_name),
                Family::Monospace => db.set_monospace_family(*fallback_name),
                Family::Cursive => db.set_cursive_family(*fallback_name),
                Family::Fantasy => db.set_fantasy_family(*fallback_name),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use usvg::fontdb::{Database, Family, Query};

    const IBM_PLEX_REGULAR: &[u8] =
        include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf");
    const LILEX_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lilex/Lilex-Regular.ttf");

    #[test]
    fn svg_stroke_width_rejects_invalid_values_and_hashes_zero_consistently() {
        for width in [-1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(std::panic::catch_unwind(|| SvgStrokeWidth::new(width)).is_err());
        }
        let hash = |width: f32| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            SvgStrokeWidth::new(width).hash(&mut hasher);
            std::hash::Hasher::finish(&hasher)
        };
        assert_eq!(SvgStrokeWidth::new(0.), SvgStrokeWidth::new(-0.));
        assert_eq!(hash(0.), hash(-0.));
    }

    #[test]
    fn svg_stroke_width_changes_the_alpha_mask_and_cache_identity() -> Result<()> {
        let renderer = SvgRenderer::new(Arc::new(()));
        let bytes = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2"><path d="M4 12h16" style="stroke-width: 2 !important"/></svg>"#;
        let base = RenderSvgParams {
            path: "stroke-test".into(),
            size: Size::new(DevicePixels(48), DevicePixels(48)),
            stroke_width: None,
        };
        let thin = RenderSvgParams {
            stroke_width: Some(SvgStrokeWidth::new(1.)),
            ..base.clone()
        };
        let thick = RenderSvgParams {
            stroke_width: Some(SvgStrokeWidth::new(4.)),
            ..base.clone()
        };
        assert!(thin != thick && thin != base);
        let alpha = |params: &RenderSvgParams| -> Result<u64> {
            Ok(renderer
                .render_alpha_mask(params, Some(bytes))?
                .expect("nonempty SVG mask")
                .1
                .iter()
                .map(|value| u64::from(*value))
                .sum())
        };
        let original = alpha(&base)?;
        assert!(alpha(&thin)? < original);
        assert!(alpha(&thick)? > original);
        assert_eq!(
            alpha(&base)?,
            original,
            "An override must not mutate the shared renderer or source asset"
        );
        let zero = RenderSvgParams {
            stroke_width: Some(SvgStrokeWidth::new(0.)),
            ..base
        };
        assert_eq!(alpha(&zero)?, 0);
        Ok(())
    }

    #[test]
    fn renders_parsed_svg_at_requested_size() -> Result<()> {
        let renderer = SvgRenderer::new(Arc::new(()));
        let svg = renderer.parse_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="24pt" height="12pt"></svg>"#,
        )?;
        let requested_size = Size::new(DevicePixels(24), DevicePixels(12));
        let image = renderer.render_parsed(&svg, SvgSize::ExactSize(requested_size))?;

        assert_eq!(image.size(0), requested_size);
        Ok(())
    }

    #[test]
    fn preserves_aspect_ratio_for_width_constrained_size() -> Result<()> {
        let renderer = SvgRenderer::new(Arc::new(()));
        let svg = renderer.parse_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="24pt" height="12pt"></svg>"#,
        )?;
        let image = renderer.render_parsed(
            &svg,
            SvgSize::Size(Size::new(DevicePixels(24), DevicePixels(24))),
        )?;

        assert_eq!(image.size(0), Size::new(DevicePixels(24), DevicePixels(12)));
        Ok(())
    }

    fn db_with_bundled_fonts() -> Database {
        let mut db = Database::new();
        db.load_font_data(IBM_PLEX_REGULAR.to_vec());
        db.load_font_data(LILEX_REGULAR.to_vec());
        db
    }

    #[test]
    fn text_with_split_glyph_clusters_in_mixed_fonts_does_not_panic() {
        let mut db = Database::new();
        db.load_font_data(IBM_PLEX_REGULAR.to_vec());
        db.load_font_data(LILEX_REGULAR.to_vec());
        let options = usvg::Options {
            fontdb: std::sync::Arc::new(db),
            ..Default::default()
        };

        // A base letter followed by a stack of combining marks. Under HarfBuzz's
        // default cluster merging every mark glyph shares the base's byte index,
        // which is the "glyph splitting" condition that triggered the panic. The
        // chunk must use two different fonts so the buggy merge path runs.
        let zalgo = "e\u{0301}\u{0302}\u{0303}\u{0304}\u{0306}\u{0307}\u{0308}\u{030a}";
        let svg = format!(
            r#"<svg viewBox="0 0 200 200" xmlns="http://www.w3.org/2000/svg"><text font-family="Lilex" font-size="32">{zalgo}<tspan font-family="IBM Plex Sans">{zalgo}</tspan></text></svg>"#
        );

        // Before the fix this aborts via panic with a message like
        // "removal index (is 5) should be < len (is 5)".
        usvg::Tree::from_data(svg.as_bytes(), &options)
            .expect("SVG with mixed-font text should parse");
    }

    #[test]
    fn test_is_emoji_presentation() {
        let cases = [
            ("a", false),
            ("Z", false),
            ("1", false),
            ("#", false),
            ("*", false),
            ("漢", false),
            ("中", false),
            ("カ", false),
            ("©", false),
            ("♥", false),
            ("😀", true),
            ("✅", true),
            ("🇺🇸", true),
            // SVG fallback is not cluster-aware yet
            ("©️", false),
            ("♥️", false),
            ("1️⃣", false),
        ];
        for (s, expected) in cases {
            assert_eq!(
                is_emoji_presentation(s.chars().next().unwrap()),
                expected,
                "for char {:?}",
                s
            );
        }
    }

    #[test]
    fn fix_generic_font_families_sets_all_families() {
        let mut db = db_with_bundled_fonts();
        fix_generic_font_families(&mut db);

        let families = [
            Family::SansSerif,
            Family::Serif,
            Family::Monospace,
            Family::Cursive,
            Family::Fantasy,
        ];

        for family in families {
            let query = Query {
                families: &[family],
                ..Default::default()
            };
            assert!(
                db.query(&query).is_some(),
                "Expected generic family {family:?} to resolve after fix_generic_font_families"
            );
        }
    }

    #[test]
    fn test_select_emoji_font_skips_family_without_glyph() {
        let mut db = db_with_bundled_fonts();

        let ibm_plex_sans = db
            .query(&usvg::fontdb::Query {
                families: &[usvg::fontdb::Family::Name("IBM Plex Sans")],
                weight: usvg::fontdb::Weight(400),
                stretch: usvg::fontdb::Stretch::Normal,
                style: usvg::fontdb::Style::Normal,
            })
            .unwrap();
        let lilex = db
            .query(&usvg::fontdb::Query {
                families: &[usvg::fontdb::Family::Name("Lilex")],
                weight: usvg::fontdb::Weight(400),
                stretch: usvg::fontdb::Stretch::Normal,
                style: usvg::fontdb::Style::Normal,
            })
            .unwrap();
        let selected = select_emoji_font('│', &[], &db, &["IBM Plex Sans", "Lilex"]).unwrap();

        assert_eq!(selected, lilex);
        assert!(!font_has_char(&db, ibm_plex_sans, '│'));
        assert!(font_has_char(&db, selected, '│'));
    }

    #[test]
    fn fix_generic_font_families_monospace_resolves_to_lilex() {
        let mut db = db_with_bundled_fonts();
        fix_generic_font_families(&mut db);

        let query = Query {
            families: &[Family::Monospace],
            ..Default::default()
        };
        let id = db.query(&query).expect("Monospace should resolve");
        let face = db.face(id).expect("Face should exist");
        assert!(
            face.families.iter().any(|(name, _)| name.contains("Lilex")),
            "Monospace should map to Lilex, got {:?}",
            face.families
        );
    }
}

/// Chooses the end from which each SVG path's stroke is revealed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SvgStrokeDirection {
    /// Reveal from the path's first point toward its last point.
    #[default]
    Forward,
    /// Reveal from the path's last point toward its first point.
    Reverse,
}

#[derive(Clone)]
enum StrokeSegment {
    Line(lyon::geom::LineSegment<f32>),
    Quadratic(lyon::geom::QuadraticBezierSegment<f32>),
    Cubic(lyon::geom::CubicBezierSegment<f32>),
}
impl StrokeSegment {
    fn length(&self) -> f32 {
        match self {
            Self::Line(line) => line.length(),
            Self::Quadratic(curve) => curve.length(),
            Self::Cubic(curve) => curve.approximate_length(0.001),
        }
    }
    fn range(&self, range: std::ops::Range<f32>) -> Self {
        match self {
            Self::Line(line) => Self::Line(line.split_range(range)),
            Self::Quadratic(curve) => Self::Quadratic(curve.split_range(range)),
            Self::Cubic(curve) => Self::Cubic(curve.split_range(range)),
        }
    }
    fn parameter(&self, distance: f32) -> f32 {
        let length = self.length();
        if distance <= 0. {
            return 0.;
        }
        if distance >= length {
            return 1.;
        }
        if matches!(self, Self::Line(_)) {
            return distance / length;
        }
        let (mut low, mut high) = (0., 1.);
        for _ in 0..20 {
            let middle = (low + high) * 0.5;
            if self.range(0. ..middle).length() < distance {
                low = middle;
            } else {
                high = middle;
            }
        }
        (low + high) * 0.5
    }
    fn start(&self) -> lyon::math::Point {
        match self {
            Self::Line(line) => line.from,
            Self::Quadratic(curve) => curve.from,
            Self::Cubic(curve) => curve.from,
        }
    }
    fn append(&self, builder: &mut crate::PathBuilder) {
        match self {
            Self::Line(line) => builder.line_to(line.to.into()),
            Self::Quadratic(curve) => builder.curve_to(curve.to.into(), curve.ctrl.into()),
            Self::Cubic(curve) => {
                builder.cubic_bezier_to(curve.to.into(), curve.ctrl1.into(), curve.ctrl2.into())
            }
        }
    }
}
struct StrokeContour {
    segments: Vec<StrokeSegment>,
    closed: bool,
}
struct StrokePath {
    contours: Vec<StrokeContour>,
    length: f32,
    stroke: usvg::Stroke,
    transform: usvg::Transform,
    opacity: f32,
}
pub(crate) struct StrokeSvg {
    width: f32,
    height: f32,
    paths: Vec<StrokePath>,
}
impl StrokeSvg {
    fn from_tree(tree: &usvg::Tree) -> Result<Self> {
        let mut result = Self {
            width: tree.size().width(),
            height: tree.size().height(),
            paths: Vec::new(),
        };
        result.collect(tree.root(), 1.)?;
        anyhow::ensure!(!result.paths.is_empty(), "no visible stroked paths");
        Ok(result)
    }
    fn collect(&mut self, group: &usvg::Group, opacity: f32) -> Result<()> {
        anyhow::ensure!(
            group.clip_path().is_none() && group.mask().is_none() && group.filters().is_empty(),
            "group clipping, masks and filters are not supported"
        );
        let opacity = opacity * group.opacity().get();
        for node in group.children() {
            match node {
                usvg::Node::Group(group) => self.collect(group, opacity)?,
                usvg::Node::Path(path) => {
                    if !path.is_visible() {
                        continue;
                    }
                    anyhow::ensure!(path.fill().is_none(), "filled path {}", node.id());
                    let stroke = path
                        .stroke()
                        .ok_or_else(|| anyhow::anyhow!("path {} has no stroke", node.id()))?;
                    anyhow::ensure!(
                        matches!(stroke.paint(), usvg::Paint::Color(_)),
                        "gradient/pattern stroke on path {}",
                        node.id()
                    );
                    anyhow::ensure!(
                        stroke.dasharray().is_none(),
                        "existing dashed stroke on path {}",
                        node.id()
                    );
                    let mut contours = Vec::new();
                    let mut segments = Vec::new();
                    let mut current = lyon::math::point(0., 0.);
                    let mut start = current;
                    let point = |p: usvg::tiny_skia_path::Point| lyon::math::point(p.x, p.y);
                    for segment in path.data().segments() {
                        use usvg::tiny_skia_path::PathSegment;
                        match segment {
                            PathSegment::MoveTo(to) => {
                                if !segments.is_empty() {
                                    contours.push(StrokeContour {
                                        segments: std::mem::take(&mut segments),
                                        closed: false,
                                    });
                                }
                                current = point(to);
                                start = current;
                            }
                            PathSegment::LineTo(to) => {
                                let to = point(to);
                                segments.push(StrokeSegment::Line(lyon::geom::LineSegment {
                                    from: current,
                                    to,
                                }));
                                current = to;
                            }
                            PathSegment::QuadTo(ctrl, to) => {
                                let to = point(to);
                                segments.push(StrokeSegment::Quadratic(
                                    lyon::geom::QuadraticBezierSegment {
                                        from: current,
                                        ctrl: point(ctrl),
                                        to,
                                    },
                                ));
                                current = to;
                            }
                            PathSegment::CubicTo(a, b, to) => {
                                let to = point(to);
                                segments.push(StrokeSegment::Cubic(
                                    lyon::geom::CubicBezierSegment {
                                        from: current,
                                        ctrl1: point(a),
                                        ctrl2: point(b),
                                        to,
                                    },
                                ));
                                current = to;
                            }
                            PathSegment::Close => {
                                if current != start {
                                    segments.push(StrokeSegment::Line(lyon::geom::LineSegment {
                                        from: current,
                                        to: start,
                                    }));
                                }
                                contours.push(StrokeContour {
                                    segments: std::mem::take(&mut segments),
                                    closed: true,
                                });
                                current = start;
                            }
                        }
                    }
                    if !segments.is_empty() {
                        contours.push(StrokeContour {
                            segments,
                            closed: false,
                        });
                    }
                    let length = contours
                        .iter()
                        .flat_map(|contour| &contour.segments)
                        .map(StrokeSegment::length)
                        .sum();
                    self.paths.push(StrokePath {
                        contours,
                        length,
                        stroke: stroke.clone(),
                        transform: path.abs_transform(),
                        opacity: opacity * stroke.opacity().get(),
                    });
                }
                usvg::Node::Image(_) | usvg::Node::Text(_) => {
                    anyhow::bail!("images and text are not supported: {}", node.id())
                }
            }
        }
        Ok(())
    }

    pub(crate) fn paths(
        &self,
        bounds: crate::Bounds<crate::Pixels>,
        progress: f32,
        direction: SvgStrokeDirection,
        width: Option<f32>,
        transformation: crate::TransformationMatrix,
        device_scale: f32,
    ) -> Result<Vec<(crate::Path<crate::Pixels>, f32)>> {
        if progress == 0.
            || bounds.size.width <= crate::px(0.)
            || bounds.size.height <= crate::px(0.)
        {
            return Ok(Vec::new());
        }
        let scale = (f32::from(bounds.size.width) / self.width)
            .min(f32::from(bounds.size.height) / self.height);
        let origin = bounds.center()
            - crate::point(
                crate::px(self.width * scale / 2.),
                crate::px(self.height * scale / 2.),
            );
        let mut result = Vec::new();
        for path in &self.paths {
            let width = width.unwrap_or_else(|| path.stroke.width().get());
            if width == 0. || path.length == 0. {
                continue;
            }
            use lyon::tessellation::{LineCap, LineJoin, StrokeOptions};
            let cap = match path.stroke.linecap() {
                usvg::LineCap::Butt => LineCap::Butt,
                usvg::LineCap::Round => LineCap::Round,
                usvg::LineCap::Square => LineCap::Square,
            };
            let join = match path.stroke.linejoin() {
                usvg::LineJoin::Miter => LineJoin::Miter,
                usvg::LineJoin::MiterClip => LineJoin::MiterClip,
                usvg::LineJoin::Round => LineJoin::Round,
                usvg::LineJoin::Bevel => LineJoin::Bevel,
            };
            let options = StrokeOptions::default()
                .with_line_width(width)
                .with_line_cap(cap)
                .with_line_join(join)
                .with_miter_limit(path.stroke.miterlimit().get())
                .with_tolerance(0.01);
            let mut builder = crate::PathBuilder::stroke(crate::px(width))
                .with_style(crate::PathStyle::Stroke(options));
            let reveal = match direction {
                SvgStrokeDirection::Forward => 0. ..path.length * progress,
                SvgStrokeDirection::Reverse => path.length * (1. - progress)..path.length,
            };
            let mut traversed = 0.;
            for contour in &path.contours {
                let contour_start = traversed;
                let contour_length: f32 = contour.segments.iter().map(StrokeSegment::length).sum();
                let mut began = false;
                for segment in &contour.segments {
                    let length = segment.length();
                    let begin = reveal.start.max(traversed);
                    let end = reveal.end.min(traversed + length);
                    if end > begin && length > 0. {
                        let trimmed = segment.range(
                            segment.parameter(begin - traversed)
                                ..segment.parameter(end - traversed),
                        );
                        if !began {
                            builder.move_to(trimmed.start().into());
                            began = true;
                        }
                        trimmed.append(&mut builder);
                    }
                    traversed += length;
                }
                if began
                    && contour.closed
                    && reveal.start <= contour_start
                    && reveal.end >= contour_start + contour_length
                {
                    builder.close();
                }
            }
            let mut geometry = builder.build()?;
            if geometry.vertices.is_empty() {
                continue;
            }
            let mut minimum = crate::point(crate::px(f32::INFINITY), crate::px(f32::INFINITY));
            let mut maximum =
                crate::point(crate::px(f32::NEG_INFINITY), crate::px(f32::NEG_INFINITY));
            for vertex in &mut geometry.vertices {
                let p = vertex.xy_position;
                let x = p.x.0 * path.transform.sx + p.y.0 * path.transform.kx + path.transform.tx;
                let y = p.x.0 * path.transform.ky + p.y.0 * path.transform.sy + path.transform.ty;
                let local = origin + crate::point(crate::px(x * scale), crate::px(y * scale));
                let device = local.map(|value| value * device_scale);
                vertex.xy_position = transformation
                    .apply(device)
                    .map(|value| value / device_scale);
                minimum.x = minimum.x.min(vertex.xy_position.x);
                minimum.y = minimum.y.min(vertex.xy_position.y);
                maximum.x = maximum.x.max(vertex.xy_position.x);
                maximum.y = maximum.y.max(vertex.xy_position.y);
            }
            geometry.bounds = crate::Bounds::from_corners(minimum, maximum);
            result.push((geometry, path.opacity));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod stroke_progress_tests {
    use super::*;
    use crate::{Bounds, Point, TransformationMatrix, px};

    const CHECK: &[u8] = include_bytes!("../../../registry/assets/icons/check-stroke.svg");
    fn bounds() -> Bounds<crate::Pixels> {
        Bounds::new(Point::default(), crate::size(px(24.), px(24.)))
    }
    fn geometry(
        document: &StrokeSvg,
        progress: f32,
        direction: SvgStrokeDirection,
        width: Option<f32>,
    ) -> Vec<(crate::Path<crate::Pixels>, f32)> {
        document
            .paths(
                bounds(),
                progress,
                direction,
                width,
                TransformationMatrix::unit(),
                1.,
            )
            .unwrap()
    }
    #[test]
    fn named_check_reveals_the_path_in_both_directions_and_retracts_without_mutation() -> Result<()>
    {
        let renderer = SvgRenderer::new(Arc::new(()));
        let document = renderer.stroke_document(&"check".into(), Some(CHECK))?;
        assert!(geometry(&document, 0., SvgStrokeDirection::Forward, None).is_empty());
        let full = geometry(&document, 1., SvgStrokeDirection::Forward, None);
        let forward = geometry(&document, 0.25, SvgStrokeDirection::Forward, None);
        let reverse = geometry(&document, 0.25, SvgStrokeDirection::Reverse, None);
        assert_eq!(full.len(), 1);
        assert!(forward[0].0.bounds.origin.x > reverse[0].0.bounds.origin.x);
        assert!(forward[0].0.bounds.size.width < full[0].0.bounds.size.width);
        assert!(reverse[0].0.bounds.size.width < full[0].0.bounds.size.width);
        for progress in [0.8, 0.5, 0.2, 0.] {
            let _ = geometry(&document, progress, SvgStrokeDirection::Reverse, None);
        }
        assert_eq!(
            geometry(&document, 1., SvgStrokeDirection::Forward, None)[0]
                .0
                .bounds,
            full[0].0.bounds
        );
        Ok(())
    }
    #[test]
    fn curve_subpaths_and_stroke_width_are_preserved_before_affine_transform() -> Result<()> {
        let renderer = SvgRenderer::new(Arc::new(()));
        let bytes = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><g transform="translate(2 3) scale(2 1)"><path d="M1 2Q4 10 8 2M2 12C4 4 8 20 12 12"/><path d="M1 20h8"/></g></svg>"#;
        let document = renderer.stroke_document(&"curves".into(), Some(bytes))?;
        let full = geometry(&document, 1., SvgStrokeDirection::Forward, Some(2.));
        let middle = geometry(&document, 0.5, SvgStrokeDirection::Forward, Some(2.));
        assert_eq!(full.len(), 2);
        assert_eq!(middle.len(), 2);
        assert!(full[0].0.vertices.len() > 6);
        let thin = geometry(&document, 1., SvgStrokeDirection::Forward, Some(1.));
        let thick = geometry(&document, 1., SvgStrokeDirection::Forward, Some(4.));
        assert!(thick[1].0.bounds.size.height > thin[1].0.bounds.size.height);
        assert!(
            (full[1].0.bounds.size.width.0 - 12.).abs() < 0.1,
            "round caps must stretch with the x2 SVG transform: {:?}",
            full[1].0.bounds
        );
        let transformed = document.paths(
            bounds(),
            1.,
            SvgStrokeDirection::Forward,
            Some(2.),
            TransformationMatrix::unit().scale(crate::size(1.5, 0.5)),
            2.,
        )?;
        assert!(
            (transformed[1].0.bounds.size.width.0 - full[1].0.bounds.size.width.0 * 1.5).abs()
                < 0.01
        );
        assert!(
            (transformed[1].0.bounds.size.height.0 - full[1].0.bounds.size.height.0 * 0.5).abs()
                < 0.01
        );
        Ok(())
    }
    #[test]
    fn progress_and_width_do_not_create_parsed_document_entries_and_cache_is_bounded() -> Result<()>
    {
        let renderer = SvgRenderer::new(Arc::new(()));
        let key: SharedString = "named-check".into();
        let document = renderer.stroke_document(&key, Some(CHECK))?;
        for frame in 0..200 {
            let cached = renderer.stroke_document(&key, Some(CHECK))?;
            assert!(Arc::ptr_eq(&document, &cached));
            let _ = geometry(
                &cached,
                frame as f32 / 199.,
                SvgStrokeDirection::Forward,
                Some(1.5 + frame as f32 / 200.),
            );
        }
        assert_eq!(renderer.stroke_documents.lock().len(), 1);
        for index in 0..80 {
            renderer.stroke_document(&format!("source-{index}").into(), Some(CHECK))?;
        }
        assert_eq!(renderer.stroke_documents.lock().len(), 64);
        Ok(())
    }
    #[test]
    fn unsupported_assets_report_the_source_and_never_fall_back() {
        let renderer = SvgRenderer::new(Arc::new(()));
        let bytes = br#"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0L10 0L10 10Z" fill="black"/></svg>"#;
        let error = renderer
            .stroke_document(&"filled-logo.svg".into(), Some(bytes))
            .err()
            .expect("filled SVG rejected")
            .to_string();
        assert!(error.contains("filled-logo.svg"));
        assert!(error.contains("filled path"));
        assert!(renderer.stroke_documents.lock().is_empty());
    }
}
