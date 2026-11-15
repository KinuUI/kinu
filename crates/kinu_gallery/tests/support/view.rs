use gpui::{
    AppContext, Bounds, Context, IntoElement, Render, TestAppContext, VisualTestContext, Window,
    div, point, prelude::*, px,
};
use kinu_ui::ColorScheme;

struct Host {
    child: gpui::AnyView,
    width: gpui::Pixels,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(self.width)
            .flex()
            .flex_col()
            .child(self.child.clone())
    }
}
pub fn host<V: Render>(
    cx: &mut TestAppContext,
    create: fn() -> V,
) -> (gpui::Entity<V>, &mut VisualTestContext) {
    host_with_width(cx, create, px(320.))
}
pub fn host_with_width<V: Render>(
    cx: &mut TestAppContext,
    create: fn() -> V,
    width: gpui::Pixels,
) -> (gpui::Entity<V>, &mut VisualTestContext) {
    cx.update(|cx| ColorScheme::set_override(Some(ColorScheme::Light), cx));
    let example = cx.new(|_| create());
    let (_, cx) = cx.add_window_view(|_, _| Host {
        child: example.clone().into(),
        width,
    });
    cx.update(|w, cx| {
        w.activate_window();
        w.draw(cx).clear(cx);
    });
    (example, cx)
}
pub fn draw(cx: &mut VisualTestContext) {
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.run_until_parked();
}
pub fn border(cx: &mut VisualTestContext, width: gpui::Pixels) -> gpui::Quad {
    cx.update(|w, _| {
        w.painted_quads()
            .into_iter()
            .find(|q| {
                q.border_widths.top.0 == w.scale_factor()
                    && q.bounds.size.width.0 == width.as_f32() * w.scale_factor()
            })
            .expect("Control border")
    })
}

// NoopTextSystem measures text but intentionally produces zero raster bounds.
// A one-pixel glyph drives the real paint path without depending on OS font rasterization.
struct RasterizedTestTextSystem;
impl gpui::PlatformTextSystem for RasterizedTestTextSystem {
    fn add_fonts(&self, fonts: Vec<std::borrow::Cow<'static, [u8]>>) -> anyhow::Result<()> {
        gpui::NoopTextSystem.add_fonts(fonts)
    }
    fn all_font_names(&self) -> Vec<String> {
        gpui::NoopTextSystem.all_font_names()
    }
    fn font_id(&self, descriptor: &gpui::Font) -> anyhow::Result<gpui::FontId> {
        gpui::NoopTextSystem.font_id(descriptor)
    }
    fn font_metrics(&self, font_id: gpui::FontId) -> gpui::FontMetrics {
        gpui::NoopTextSystem.font_metrics(font_id)
    }
    fn typographic_bounds(
        &self,
        font_id: gpui::FontId,
        glyph_id: gpui::GlyphId,
    ) -> anyhow::Result<Bounds<f32>> {
        gpui::NoopTextSystem.typographic_bounds(font_id, glyph_id)
    }
    fn advance(
        &self,
        font_id: gpui::FontId,
        glyph_id: gpui::GlyphId,
    ) -> anyhow::Result<gpui::Size<f32>> {
        gpui::NoopTextSystem.advance(font_id, glyph_id)
    }
    fn glyph_for_char(&self, font_id: gpui::FontId, ch: char) -> Option<gpui::GlyphId> {
        gpui::NoopTextSystem.glyph_for_char(font_id, ch)
    }
    fn glyph_raster_bounds(
        &self,
        _: &gpui::RenderGlyphParams,
    ) -> anyhow::Result<Bounds<gpui::DevicePixels>> {
        Ok(Bounds::new(
            point(gpui::DevicePixels(0), gpui::DevicePixels(0)),
            gpui::size(gpui::DevicePixels(1), gpui::DevicePixels(1)),
        ))
    }
    fn rasterize_glyph(
        &self,
        _: &gpui::RenderGlyphParams,
        bounds: Bounds<gpui::DevicePixels>,
    ) -> anyhow::Result<(gpui::Size<gpui::DevicePixels>, Vec<u8>)> {
        Ok((bounds.size, vec![255]))
    }
    fn layout_line(
        &self,
        text: &str,
        font_size: gpui::Pixels,
        runs: &[gpui::FontRun],
    ) -> gpui::LineLayout {
        gpui::NoopTextSystem.layout_line(text, font_size, runs)
    }
    fn recommended_rendering_mode(
        &self,
        font_id: gpui::FontId,
        font_size: gpui::Pixels,
    ) -> gpui::TextRenderingMode {
        gpui::NoopTextSystem.recommended_rendering_mode(font_id, font_size)
    }
}
pub fn text_context(cx: &TestAppContext) -> TestAppContext {
    TestAppContext::build_with_text_system(
        cx.dispatcher.clone(),
        cx.test_function_name(),
        std::sync::Arc::new(RasterizedTestTextSystem),
    )
}

/// Removes only the public icon utility import before checking for hidden host dependencies.
/// All other crate-relative imports and references remain visible to the caller's checks.
pub fn source_without_public_icon_import(source: &str) -> String {
    source
        .lines()
        .filter(|line| line.trim() != "use crate::ui::icon::{Icon, IconName};")
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parses the same single settings file distributed to applications.
pub fn theme_palette() -> kinu_gallery::theme::ThemePalette {
    kinu_gallery::theme::load(
        include_str!("../../../../registry/theme.toml"),
        "registry/theme.toml",
    )
    .expect("Valid application theme fixture")
}
pub fn install_theme(cx: &mut gpui::App) {
    theme_palette().apply(cx);
}
pub fn tokens() -> kinu_gallery::ui::utils::presentation::ComponentTheme {
    kinu_gallery::ui::utils::presentation::ComponentTheme::from_palette(&theme_palette())
}

/// Compares rendered color channels across equivalent HSL and OKLCH representations.
#[track_caller]
pub fn assert_color_rgba(actual: gpui::Hsla, expected: gpui::Rgba) {
    let actual = actual.to_rgb();
    for (actual_channel, expected_channel) in [
        (actual.r, expected.r),
        (actual.g, expected.g),
        (actual.b, expected.b),
        (actual.a, expected.a),
    ] {
        assert!(
            (actual_channel - expected_channel).abs() < 0.00001,
            "Rendered color differs: actual={actual:?}, expected={expected:?}"
        );
    }
}
