use anyhow::{Context as _, bail};
use schemars::{JsonSchema, json_schema};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{self, Visitor},
};
use std::borrow::Cow;
use std::{
    fmt::{self, Display, Formatter},
    hash::{Hash, Hasher},
};

/// Convert an RGB hex color code number to a color type
pub fn rgb(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes().map(|b| (b as f32) / 255.0);
    Rgba { r, g, b, a: 1.0 }
}

/// Convert an RGBA hex color code number to [`Rgba`]
pub fn rgba(hex: u32) -> Rgba {
    let [r, g, b, a] = hex.to_be_bytes().map(|b| (b as f32) / 255.0);
    Rgba { r, g, b, a }
}

/// Swap from RGBA with premultiplied alpha to BGRA
pub fn swap_rgba_pa_to_bgra(color: &mut [u8]) {
    color.swap(0, 2);
    if color[3] > 0 {
        let a = color[3] as f32 / 255.;
        color[0] = (color[0] as f32 / a) as u8;
        color[1] = (color[1] as f32 / a) as u8;
        color[2] = (color[2] as f32 / a) as u8;
    }
}

/// An OKLCH color with an unpremultiplied alpha channel.
///
/// Conversion uses the Oklab matrices by Björn Ottosson and the CSS Color 4
/// binary-search local-MINDE mapping to sRGB. Mixing retains OKLCH coordinates
/// until conversion, so source palettes need not be rounded to RGB bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklcha {
    lightness: f64,
    chroma: f64,
    hue: f64,
    alpha: f64,
}

impl Oklcha {
    /// Creates a color with lightness/alpha in 0..=1, nonnegative chroma, and hue in degrees.
    pub fn new(lightness: f64, chroma: f64, hue: f64, alpha: f64) -> Self {
        Self::try_new(lightness, chroma, hue, alpha).expect("Invalid OKLCH components")
    }

    /// Validates canonical components without panicking; finite hues wrap at 360 degrees.
    pub fn try_new(lightness: f64, chroma: f64, hue: f64, alpha: f64) -> anyhow::Result<Self> {
        anyhow::ensure!(
            lightness.is_finite() && (0.0..=1.0).contains(&lightness),
            "OKLCH lightness must be finite and in 0..=1, got {lightness}"
        );
        anyhow::ensure!(
            chroma.is_finite() && chroma >= 0.0,
            "OKLCH chroma must be finite and nonnegative, got {chroma}"
        );
        anyhow::ensure!(hue.is_finite(), "OKLCH hue must be finite, got {hue}");
        anyhow::ensure!(
            alpha.is_finite() && (0.0..=1.0).contains(&alpha),
            "OKLCH alpha must be finite and in 0..=1, got {alpha}"
        );
        Ok(Self {
            lightness,
            chroma,
            hue: hue.rem_euclid(360.0),
            alpha,
        })
    }

    /// Returns the lightness, chroma, hue in degrees, and alpha, without gamut mapping.
    pub fn components(self) -> [f64; 4] {
        [self.lightness, self.chroma, self.hue, self.alpha]
    }

    /// Multiplies alpha while retaining the original OKLCH coordinates.
    pub fn opacity(self, factor: f64) -> Self {
        assert!(
            factor.is_finite() && (0.0..=1.0).contains(&factor),
            "Opacity must be finite and in 0..=1, got {factor}"
        );
        Self {
            alpha: self.alpha * factor,
            ..self
        }
    }

    /// Interpolates in OKLCH using CSS shorter-hue and premultiplied-alpha rules.
    /// `other_weight` is the normalized share of the second color, in 0..=1.
    pub fn mix(self, other: Self, other_weight: f64) -> Self {
        assert!(
            other_weight.is_finite() && (0.0..=1.0).contains(&other_weight),
            "Mix weight must be finite and in 0..=1, got {other_weight}"
        );
        let left = 1.0 - other_weight;
        let alpha = self.alpha * left + other.alpha * other_weight;
        let (h1, h2) = match (self.chroma <= 0.000004, other.chroma <= 0.000004) {
            (true, false) => (other.hue, other.hue),
            (false, true) => (self.hue, self.hue),
            _ => (self.hue, other.hue),
        };
        let delta = h2 - h1;
        let delta = if delta > 180.0 {
            delta - 360.0
        } else if delta < -180.0 {
            delta + 360.0
        } else {
            delta
        };
        if alpha == 0.0 {
            return Self::new(0.0, 0.0, h1 + delta * other_weight, 0.0);
        }
        Self::new(
            (self.lightness * self.alpha * left + other.lightness * other.alpha * other_weight)
                / alpha,
            (self.chroma * self.alpha * left + other.chroma * other.alpha * other_weight) / alpha,
            h1 + delta * other_weight,
            alpha,
        )
    }

    fn lab(self) -> [f64; 3] {
        let angle = self.hue.to_radians();
        [
            self.lightness,
            self.chroma * angle.cos(),
            self.chroma * angle.sin(),
        ]
    }

    fn linear_srgb(self) -> [f64; 3] {
        let [l, a, b] = self.lab();
        let ll = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let mm = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let ss = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        [
            4.0767416621 * ll - 3.3077115913 * mm + 0.2309699292 * ss,
            -1.2684380046 * ll + 2.6097574011 * mm - 0.3413193965 * ss,
            -0.0041960863 * ll - 0.7034186147 * mm + 1.7076147010 * ss,
        ]
    }

    /// Converts to the renderer's sRGB gamut, preserving in-gamut values and alpha.
    pub fn to_rgba(self) -> Rgba {
        if self.lightness >= 1.0 {
            return Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: self.alpha as f32,
            };
        }
        if self.lightness <= 0.0 {
            return Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: self.alpha as f32,
            };
        }
        let rgb = self.linear_srgb();
        let in_gamut = |channels: [f64; 3]| channels.iter().all(|v| (0.0..=1.0).contains(v));
        let clip = |channels: [f64; 3]| channels.map(|v| v.clamp(0.0, 1.0));
        let distance = |color: Self, channels: [f64; 3]| {
            let lab = linear_srgb_to_oklab(channels);
            color
                .lab()
                .into_iter()
                .zip(lab)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        let mapped = if in_gamut(rgb) {
            rgb
        } else {
            let mut clipped = clip(rgb);
            if distance(self, clipped) >= 0.02 {
                let mut low = 0.0;
                let mut high = self.chroma;
                let mut low_in_gamut = true;
                while high - low > 0.0001 {
                    let chroma = (low + high) / 2.0;
                    let current = Self { chroma, ..self };
                    let channels = current.linear_srgb();
                    if low_in_gamut && in_gamut(channels) {
                        low = chroma;
                        continue;
                    }
                    clipped = clip(channels);
                    let difference = distance(current, clipped);
                    if difference < 0.02 {
                        if 0.02 - difference < 0.0001 {
                            break;
                        }
                        low_in_gamut = false;
                        low = chroma;
                    } else {
                        high = chroma;
                    }
                }
            }
            clipped
        };
        let [r, g, b] = mapped.map(|v| {
            if v <= 0.0031308 {
                12.92 * v
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            }
        });
        Rgba {
            r: r as f32,
            g: g as f32,
            b: b as f32,
            a: self.alpha as f32,
        }
    }
}

const CSS_COLOR_FORMATS: &str = "Expected #rgb/#rgba/#rrggbb/#rrggbbaa, oklch(L C H / A), rgb()/rgba(), or hsl()/hsla(); finite numeric/percentage components, deg/grad/rad/turn hues; no none, calc, var, or relative colors";

impl std::str::FromStr for Oklcha {
    type Err = anyhow::Error;
    fn from_str(input: &str) -> anyhow::Result<Self> {
        parse_css_oklch(input)
            .with_context(|| format!("Invalid color {input:?}. {CSS_COLOR_FORMATS}"))
    }
}
struct OklchaVisitor;
impl Visitor<'_> for OklchaVisitor {
    type Value = Oklcha;
    fn expecting(&self, formatter: &mut Formatter) -> fmt::Result {
        formatter.write_str(CSS_COLOR_FORMATS)
    }
    fn visit_str<E: de::Error>(self, value: &str) -> Result<Oklcha, E> {
        value.parse().map_err(E::custom)
    }
}
impl<'de> Deserialize<'de> for Oklcha {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(OklchaVisitor)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum CssColorUnit {
    Number,
    Percentage,
    Deg,
    Grad,
    Rad,
    Turn,
}
#[derive(Clone, Copy)]
struct CssColorNumber {
    value: f64,
    unit: CssColorUnit,
}
impl CssColorNumber {
    fn parse(source: &str) -> anyhow::Result<Self> {
        static NUMBER: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r"^([+-]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)(%|deg|grad|rad|turn)?$").expect("CSS numeric literal grammar")
        });
        let normalized = source.to_ascii_lowercase();
        let captures = NUMBER
            .captures(&normalized)
            .with_context(|| format!("Invalid CSS numeric component {source:?}"))?;
        let value: f64 = captures[1].parse()?;
        anyhow::ensure!(
            value.is_finite(),
            "CSS component must be finite: {source:?}"
        );
        let unit = match captures.get(2).map(|m| m.as_str()) {
            None => CssColorUnit::Number,
            Some("%") => CssColorUnit::Percentage,
            Some("deg") => CssColorUnit::Deg,
            Some("grad") => CssColorUnit::Grad,
            Some("rad") => CssColorUnit::Rad,
            Some("turn") => CssColorUnit::Turn,
            Some(other) => bail!("Invalid CSS unit {other:?}"),
        };
        Ok(Self { value, unit })
    }
    fn bounded(self, name: &str, numeric_max: f64) -> anyhow::Result<f64> {
        let maximum = match self.unit {
            CssColorUnit::Number => numeric_max,
            CssColorUnit::Percentage => 100.,
            _ => bail!("{name} accepts a number or percentage, got an angle"),
        };
        anyhow::ensure!(
            (0.0..=maximum).contains(&self.value),
            "{name} must be in 0..={maximum}, got {}",
            self.value
        );
        Ok(self.value / maximum)
    }
    fn chroma(self) -> anyhow::Result<f64> {
        anyhow::ensure!(
            self.value >= 0.,
            "OKLCH chroma must be nonnegative, got {}",
            self.value
        );
        match self.unit {
            CssColorUnit::Number => Ok(self.value),
            CssColorUnit::Percentage => Ok(self.value * 0.004),
            _ => bail!("OKLCH chroma accepts a number or percentage, got an angle"),
        }
    }
    fn hue(self) -> anyhow::Result<f64> {
        let degrees = match self.unit {
            CssColorUnit::Number | CssColorUnit::Deg => self.value.rem_euclid(360.),
            CssColorUnit::Grad => self.value.rem_euclid(400.) * 0.9,
            CssColorUnit::Rad => self.value.rem_euclid(std::f64::consts::TAU).to_degrees(),
            CssColorUnit::Turn => self.value.rem_euclid(1.) * 360.,
            CssColorUnit::Percentage => bail!("Hue accepts a number or angle, not a percentage"),
        };
        anyhow::ensure!(
            degrees.is_finite(),
            "Hue conversion must remain finite, got {}",
            self.value
        );
        Ok(degrees.rem_euclid(360.))
    }
}
#[derive(PartialEq, Eq)]
enum CssColorSyntax {
    Modern,
    Legacy,
}
struct CssColorArguments {
    components: [CssColorNumber; 3],
    alpha: f64,
    syntax: CssColorSyntax,
}
impl CssColorArguments {
    fn parse(body: &str) -> anyhow::Result<Self> {
        let (parts, alpha, syntax) = if body.contains(',') {
            anyhow::ensure!(!body.contains('/'), "Comma syntax cannot contain a slash");
            let parts: Vec<_> = body.split(',').map(str::trim).collect();
            anyhow::ensure!(
                (3..=4).contains(&parts.len()),
                "Comma syntax requires three components and optional alpha"
            );
            let alpha = if parts.len() == 4 {
                Some(parts[3])
            } else {
                None
            };
            (parts[..3].to_vec(), alpha, CssColorSyntax::Legacy)
        } else {
            let (components, alpha) = match body.split_once('/') {
                Some((components, alpha)) => (components, Some(alpha.trim())),
                None => (body, None),
            };
            (
                components.split_ascii_whitespace().collect::<Vec<_>>(),
                alpha,
                CssColorSyntax::Modern,
            )
        };
        anyhow::ensure!(
            parts.len() == 3,
            "Color functions require exactly three components, got {}",
            parts.len()
        );
        let components = [
            CssColorNumber::parse(parts[0])?,
            CssColorNumber::parse(parts[1])?,
            CssColorNumber::parse(parts[2])?,
        ];
        let alpha = match alpha {
            Some(value) => CssColorNumber::parse(value)?.bounded("Alpha", 1.)?,
            None => 1.,
        };
        Ok(Self {
            components,
            alpha,
            syntax,
        })
    }
}
fn parse_css_oklch(input: &str) -> anyhow::Result<Oklcha> {
    let input = input.trim();
    if input.starts_with('#') {
        return Ok(Rgba::try_from(input)?.into());
    }
    let (name, body) = input
        .split_once('(')
        .context("Expected a supported CSS color function")?;
    let body = body
        .strip_suffix(')')
        .context("Color function must end with a closing parenthesis")?;
    let arguments = CssColorArguments::parse(body)?;
    let [first, second, third] = arguments.components;
    match name.to_ascii_lowercase().as_str() {
        "oklch" => {
            anyhow::ensure!(
                arguments.syntax == CssColorSyntax::Modern,
                "OKLCH requires space-separated components"
            );
            Oklcha::try_new(
                first.bounded("OKLCH lightness", 1.)?,
                second.chroma()?,
                third.hue()?,
                arguments.alpha,
            )
        }
        "rgb" | "rgba" => {
            if arguments.syntax == CssColorSyntax::Legacy {
                anyhow::ensure!(
                    first.unit == second.unit && second.unit == third.unit,
                    "Legacy RGB cannot mix numbers and percentages"
                );
            }
            Ok(Rgba {
                r: first.bounded("Red", 255.)? as f32,
                g: second.bounded("Green", 255.)? as f32,
                b: third.bounded("Blue", 255.)? as f32,
                a: arguments.alpha as f32,
            }
            .into())
        }
        "hsl" | "hsla" => {
            if arguments.syntax == CssColorSyntax::Legacy {
                anyhow::ensure!(
                    second.unit == CssColorUnit::Percentage
                        && third.unit == CssColorUnit::Percentage,
                    "Legacy HSL requires saturation and lightness percentages"
                );
            }
            let color = Hsla {
                h: (first.hue()? / 360.) as f32,
                s: second.bounded("Saturation", 100.)? as f32,
                l: third.bounded("HSL lightness", 100.)? as f32,
                a: arguments.alpha as f32,
            };
            Ok(Rgba::from(color).into())
        }
        _ => bail!("Unsupported color function {name:?}"),
    }
}

fn linear_srgb_to_oklab([r, g, b]: [f64; 3]) -> [f64; 3] {
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

impl From<Rgba> for Oklcha {
    fn from(color: Rgba) -> Self {
        let channels = [color.r, color.g, color.b].map(|v| {
            let v = f64::from(v);
            if v.abs() <= 0.04045 {
                v / 12.92
            } else {
                v.signum() * ((v.abs() + 0.055) / 1.055).powf(2.4)
            }
        });
        let [l, a, b] = linear_srgb_to_oklab(channels);
        Self {
            lightness: l,
            chroma: a.hypot(b),
            hue: b.atan2(a).to_degrees().rem_euclid(360.0),
            alpha: f64::from(color.a),
        }
    }
}

impl From<Oklcha> for Rgba {
    fn from(color: Oklcha) -> Self {
        color.to_rgba()
    }
}
impl From<Oklcha> for Hsla {
    fn from(color: Oklcha) -> Self {
        color.to_rgba().into()
    }
}

/// An RGBA color
#[derive(PartialEq, Clone, Copy, Default)]
#[repr(C)]
pub struct Rgba {
    /// The red component of the color, in the range 0.0 to 1.0
    pub r: f32,
    /// The green component of the color, in the range 0.0 to 1.0
    pub g: f32,
    /// The blue component of the color, in the range 0.0 to 1.0
    pub b: f32,
    /// The alpha component of the color, in the range 0.0 to 1.0
    pub a: f32,
}

impl fmt::Debug for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "rgba({:#010x})", u32::from(*self))
    }
}

impl Rgba {
    /// Create a new [`Rgba`] color by blending this and another color together
    pub fn blend(&self, other: Rgba) -> Self {
        if other.a >= 1.0 {
            other
        } else if other.a <= 0.0 {
            *self
        } else {
            Rgba {
                r: (self.r * (1.0 - other.a)) + (other.r * other.a),
                g: (self.g * (1.0 - other.a)) + (other.g * other.a),
                b: (self.b * (1.0 - other.a)) + (other.b * other.a),
                a: self.a,
            }
        }
    }

    /// Returns a new RGBA color with the same red, green and blue channels, but
    /// with a new alpha value.
    ///
    /// Example:
    /// ```
    /// use gpui::rgba;
    /// let color = rgba(0xFF0000FF);
    /// let faded = color.alpha(0.25);
    /// assert_eq!(faded.a, 0.25);
    /// ```
    ///
    /// This will return a red color with 25% opacity.
    ///
    /// Example:
    /// ```
    /// use gpui::rgba;
    /// let color = rgba(0x3399FFCC);
    /// let transparent = color.alpha(0.0);
    /// assert_eq!(transparent.a, 0.0);
    /// ```
    ///
    /// This will return the same blue color, fully transparent.
    pub fn alpha(&self, a: f32) -> Self {
        Rgba {
            r: self.r,
            g: self.g,
            b: self.b,
            a: a.clamp(0., 1.),
        }
    }

    /// Returns a new RGBA color with the same red, green, and blue channels,
    /// but with the alpha channel multiplied by the given factor.
    ///
    /// Example:
    /// ```
    /// use gpui::rgba;
    /// let color = rgba(0xFF0000FF); // Fully opaque red
    /// let faded = color.opacity(0.5);
    /// assert_eq!(faded.a, 0.5);
    /// ```
    ///
    /// This will return a red color with 50% opacity.
    ///
    /// Example:
    /// ```
    /// use gpui::rgba;
    /// let color = rgba(0x3399FFCC); // A light blue with 80% opacity
    /// let faded = color.opacity(0.5);
    /// assert!((faded.a - 0.4).abs() < 1e-6);
    /// ```
    ///
    /// This will return the same blue color scaled down to 40% opacity.
    pub fn opacity(&self, factor: f32) -> Self {
        Rgba {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a * factor.clamp(0., 1.),
        }
    }
}

impl From<Rgba> for u32 {
    fn from(rgba: Rgba) -> Self {
        let r = (rgba.r * 255.0) as u32;
        let g = (rgba.g * 255.0) as u32;
        let b = (rgba.b * 255.0) as u32;
        let a = (rgba.a * 255.0) as u32;
        (r << 24) | (g << 16) | (b << 8) | a
    }
}

struct RgbaVisitor;

impl Visitor<'_> for RgbaVisitor {
    type Value = Rgba;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a string in the format #rrggbb or #rrggbbaa")
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Rgba, E> {
        Rgba::try_from(value).map_err(E::custom)
    }
}

impl JsonSchema for Rgba {
    fn schema_name() -> Cow<'static, str> {
        "Rgba".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        json_schema!({
            "type": "string",
            "pattern": "^#([0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$"
        })
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(RgbaVisitor)
    }
}

impl Serialize for Rgba {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let r = (self.r * 255.0).round() as u8;
        let g = (self.g * 255.0).round() as u8;
        let b = (self.b * 255.0).round() as u8;
        let a = (self.a * 255.0).round() as u8;

        let s = format!("#{r:02x}{g:02x}{b:02x}{a:02x}");
        serializer.serialize_str(&s)
    }
}

impl From<Hsla> for Rgba {
    fn from(color: Hsla) -> Self {
        let h = color.h;
        let s = color.s;
        let l = color.l;

        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - ((h * 6.0) % 2.0 - 1.0).abs());
        let m = l - c / 2.0;
        let cm = c + m;
        let xm = x + m;

        let (r, g, b) = match (h * 6.0).floor() as i32 {
            0 | 6 => (cm, xm, m),
            1 => (xm, cm, m),
            2 => (m, cm, xm),
            3 => (m, xm, cm),
            4 => (xm, m, cm),
            _ => (cm, m, xm),
        };

        Rgba {
            r: r.clamp(0., 1.),
            g: g.clamp(0., 1.),
            b: b.clamp(0., 1.),
            a: color.a,
        }
    }
}

impl TryFrom<&'_ str> for Rgba {
    type Error = anyhow::Error;

    fn try_from(value: &'_ str) -> Result<Self, Self::Error> {
        const RGB: usize = "rgb".len();
        const RGBA: usize = "rgba".len();
        const RRGGBB: usize = "rrggbb".len();
        const RRGGBBAA: usize = "rrggbbaa".len();

        const EXPECTED_FORMATS: &str = "Expected #rgb, #rgba, #rrggbb, or #rrggbbaa";
        const INVALID_UNICODE: &str = "invalid unicode characters in color";

        let Some(("", hex)) = value.trim().split_once('#') else {
            bail!("invalid RGBA hex color: '{value}'. {EXPECTED_FORMATS}");
        };

        let (r, g, b, a) = match hex.len() {
            RGB | RGBA => {
                let r = u8::from_str_radix(
                    hex.get(0..1).with_context(|| {
                        format!("{INVALID_UNICODE}: r component of #rgb/#rgba for value: '{value}'")
                    })?,
                    16,
                )?;
                let g = u8::from_str_radix(
                    hex.get(1..2).with_context(|| {
                        format!("{INVALID_UNICODE}: g component of #rgb/#rgba for value: '{value}'")
                    })?,
                    16,
                )?;
                let b = u8::from_str_radix(
                    hex.get(2..3).with_context(|| {
                        format!("{INVALID_UNICODE}: b component of #rgb/#rgba for value: '{value}'")
                    })?,
                    16,
                )?;
                let a = if hex.len() == RGBA {
                    u8::from_str_radix(
                        hex.get(3..4).with_context(|| {
                            format!("{INVALID_UNICODE}: a component of #rgba for value: '{value}'")
                        })?,
                        16,
                    )?
                } else {
                    0xf
                };

                /// Duplicates a given hex digit.
                /// E.g., `0xf` -> `0xff`.
                const fn duplicate(value: u8) -> u8 {
                    (value << 4) | value
                }

                (duplicate(r), duplicate(g), duplicate(b), duplicate(a))
            }
            RRGGBB | RRGGBBAA => {
                let r = u8::from_str_radix(
                    hex.get(0..2).with_context(|| {
                        format!(
                            "{}: r component of #rrggbb/#rrggbbaa for value: '{}'",
                            INVALID_UNICODE, value
                        )
                    })?,
                    16,
                )?;
                let g = u8::from_str_radix(
                    hex.get(2..4).with_context(|| {
                        format!(
                            "{INVALID_UNICODE}: g component of #rrggbb/#rrggbbaa for value: '{value}'"
                        )
                    })?,
                    16,
                )?;
                let b = u8::from_str_radix(
                    hex.get(4..6).with_context(|| {
                        format!(
                            "{INVALID_UNICODE}: b component of #rrggbb/#rrggbbaa for value: '{value}'"
                        )
                    })?,
                    16,
                )?;
                let a = if hex.len() == RRGGBBAA {
                    u8::from_str_radix(
                        hex.get(6..8).with_context(|| {
                            format!(
                                "{INVALID_UNICODE}: a component of #rrggbbaa for value: '{value}'"
                            )
                        })?,
                        16,
                    )?
                } else {
                    0xff
                };
                (r, g, b, a)
            }
            _ => bail!("invalid RGBA hex color: '{value}'. {EXPECTED_FORMATS}"),
        };

        Ok(Rgba {
            r: r as f32 / 255.,
            g: g as f32 / 255.,
            b: b as f32 / 255.,
            a: a as f32 / 255.,
        })
    }
}

/// An HSLA color
#[derive(Default, Copy, Clone, Debug)]
#[repr(C)]
pub struct Hsla {
    /// Hue, in a range from 0 to 1
    pub h: f32,

    /// Saturation, in a range from 0 to 1
    pub s: f32,

    /// Lightness, in a range from 0 to 1
    pub l: f32,

    /// Alpha, in a range from 0 to 1
    pub a: f32,
}

#[cfg(feature = "proptest")]
mod property {
    use super::Hsla;
    use proptest::prelude::*;

    impl Hsla {
        /// Proptest [`Strategy`] that produces opaque colors (i.e. alpha = 1).
        ///
        /// For truly arbitrary colors, use the [`Arbitrary`] implementation.
        pub fn opaque_strategy() -> impl Strategy<Value = Self> {
            (0.0f32..=1.0, 0.0f32..=1.0, 0.0f32..=1.0).prop_map(|(h, s, l)| Hsla { h, s, l, a: 1. })
        }
    }

    impl Arbitrary for Hsla {
        type Strategy = BoxedStrategy<Self>;
        type Parameters = ();

        fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
            (0.0f32..=1.0, 0.0f32..=1.0, 0.0f32..=1.0, 0.0f32..=1.0)
                .prop_map(|(h, s, l, a)| Hsla { h, s, l, a })
                .boxed()
        }
    }
}

impl PartialEq for Hsla {
    fn eq(&self, other: &Self) -> bool {
        self.h
            .total_cmp(&other.h)
            .then(self.s.total_cmp(&other.s))
            .then(self.l.total_cmp(&other.l).then(self.a.total_cmp(&other.a)))
            .is_eq()
    }
}

impl PartialOrd for Hsla {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Hsla {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.h
            .total_cmp(&other.h)
            .then(self.s.total_cmp(&other.s))
            .then(self.l.total_cmp(&other.l).then(self.a.total_cmp(&other.a)))
    }
}

impl Eq for Hsla {}

impl Hash for Hsla {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(u32::from_be_bytes(self.h.to_be_bytes()));
        state.write_u32(u32::from_be_bytes(self.s.to_be_bytes()));
        state.write_u32(u32::from_be_bytes(self.l.to_be_bytes()));
        state.write_u32(u32::from_be_bytes(self.a.to_be_bytes()));
    }
}

impl Display for Hsla {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "hsla({:.2}, {:.2}%, {:.2}%, {:.2})",
            self.h * 360.,
            self.s * 100.,
            self.l * 100.,
            self.a
        )
    }
}

/// Construct an [`Hsla`] object from plain values
pub const fn hsla(h: f32, s: f32, l: f32, a: f32) -> Hsla {
    Hsla {
        h: h.clamp(0., 1.),
        s: s.clamp(0., 1.),
        l: l.clamp(0., 1.),
        a: a.clamp(0., 1.),
    }
}

/// Pure black in [`Hsla`]
pub const fn black() -> Hsla {
    Hsla {
        h: 0.,
        s: 0.,
        l: 0.,
        a: 1.,
    }
}

/// Transparent black in [`Hsla`]
pub const fn transparent_black() -> Hsla {
    Hsla {
        h: 0.,
        s: 0.,
        l: 0.,
        a: 0.,
    }
}

/// Transparent white in [`Hsla`]
pub const fn transparent_white() -> Hsla {
    Hsla {
        h: 0.,
        s: 0.,
        l: 1.,
        a: 0.,
    }
}

/// Opaque grey in [`Hsla`], values will be clamped to the range [0, 1]
pub const fn opaque_grey(lightness: f32, opacity: f32) -> Hsla {
    Hsla {
        h: 0.,
        s: 0.,
        l: lightness.clamp(0., 1.),
        a: opacity.clamp(0., 1.),
    }
}

/// Pure white in [`Hsla`]
pub const fn white() -> Hsla {
    Hsla {
        h: 0.,
        s: 0.,
        l: 1.,
        a: 1.,
    }
}

/// The color red in [`Hsla`]
pub const fn red() -> Hsla {
    Hsla {
        h: 0.,
        s: 1.,
        l: 0.5,
        a: 1.,
    }
}

/// The color blue in [`Hsla`]
pub const fn blue() -> Hsla {
    Hsla {
        h: 0.6666666667,
        s: 1.,
        l: 0.5,
        a: 1.,
    }
}

/// The color green in [`Hsla`]
pub const fn green() -> Hsla {
    Hsla {
        h: 0.3333333333,
        s: 1.,
        l: 0.25,
        a: 1.,
    }
}

/// The color yellow in [`Hsla`]
pub const fn yellow() -> Hsla {
    Hsla {
        h: 0.1666666667,
        s: 1.,
        l: 0.5,
        a: 1.,
    }
}

impl Hsla {
    /// Converts this HSLA color to an RGBA color.
    pub fn to_rgb(self) -> Rgba {
        self.into()
    }

    /// The color red
    pub const fn red() -> Self {
        red()
    }

    /// The color green
    pub const fn green() -> Self {
        green()
    }

    /// The color blue
    pub const fn blue() -> Self {
        blue()
    }

    /// The color black
    pub const fn black() -> Self {
        black()
    }

    /// The color white
    pub const fn white() -> Self {
        white()
    }

    /// The color transparent black
    pub const fn transparent_black() -> Self {
        transparent_black()
    }

    /// Returns true if the HSLA color is fully transparent, false otherwise.
    pub fn is_transparent(&self) -> bool {
        self.a == 0.0
    }

    /// Returns true if the HSLA color is fully opaque, false otherwise.
    pub fn is_opaque(&self) -> bool {
        self.a == 1.0
    }

    /// Blends `other` on top of `self` based on `other`'s alpha value. The resulting color is a combination of `self`'s and `other`'s colors.
    ///
    /// If `other`'s alpha value is 1.0 or greater, `other` color is fully opaque, thus `other` is returned as the output color.
    /// If `other`'s alpha value is 0.0 or less, `other` color is fully transparent, thus `self` is returned as the output color.
    /// Else, the output color is calculated as a blend of `self` and `other` based on their weighted alpha values.
    ///
    /// Assumptions:
    /// - Alpha values are contained in the range [0, 1], with 1 as fully opaque and 0 as fully transparent.
    /// - The relative contributions of `self` and `other` is based on `self`'s alpha value (`self.a`) and `other`'s  alpha value (`other.a`), `self` contributing `self.a * (1.0 - other.a)` and `other` contributing its own alpha value.
    /// - RGB color components are contained in the range [0, 1].
    /// - If `self` and `other` colors are out of the valid range, the blend operation's output and behavior is undefined.
    pub fn blend(self, other: Hsla) -> Hsla {
        let alpha = other.a;

        if alpha >= 1.0 {
            other
        } else if alpha <= 0.0 {
            self
        } else {
            let converted_self = Rgba::from(self);
            let converted_other = Rgba::from(other);
            let blended_rgb = converted_self.blend(converted_other);
            Hsla::from(blended_rgb)
        }
    }

    /// Returns a new HSLA color with the same hue, and lightness, but with no saturation.
    pub fn grayscale(&self) -> Self {
        Hsla {
            h: self.h,
            s: 0.,
            l: self.l,
            a: self.a,
        }
    }

    /// Fade out the color by a given factor. This factor should be between 0.0 and 1.0.
    /// Where 0.0 will leave the color unchanged, and 1.0 will completely fade out the color.
    pub fn fade_out(&mut self, factor: f32) {
        self.a *= 1.0 - factor.clamp(0., 1.);
    }

    /// Multiplies the alpha value of the color by a given factor
    /// and returns a new HSLA color.
    ///
    /// Useful for transforming colors with dynamic opacity,
    /// like a color from an external source.
    ///
    /// Example:
    /// ```
    /// let color = gpui::red();
    /// let faded_color = color.opacity(0.5);
    /// assert_eq!(faded_color.a, 0.5);
    /// ```
    ///
    /// This will return a red color with half the opacity.
    ///
    /// Example:
    /// ```
    /// use gpui::hsla;
    /// let color = hsla(0.7, 1.0, 0.5, 0.7); // A saturated blue
    /// let faded_color = color.opacity(0.16);
    /// assert!((faded_color.a - 0.112).abs() < 1e-6);
    /// ```
    ///
    /// This will return a blue color with around ~10% opacity,
    /// suitable for an element's hover or selected state.
    ///
    pub fn opacity(&self, factor: f32) -> Self {
        Hsla {
            h: self.h,
            s: self.s,
            l: self.l,
            a: self.a * factor.clamp(0., 1.),
        }
    }

    /// Returns a new HSLA color with the same hue, saturation,
    /// and lightness, but with a new alpha value.
    ///
    /// Example:
    /// ```
    /// let color = gpui::red();
    /// let red_color = color.alpha(0.25);
    /// assert_eq!(red_color.a, 0.25);
    /// ```
    ///
    /// This will return a red color with 25% opacity.
    ///
    /// Example:
    /// ```
    /// use gpui::hsla;
    /// let color = hsla(0.7, 1.0, 0.5, 0.7); // A saturated blue
    /// let faded_color = color.alpha(0.25);
    /// assert_eq!(faded_color.a, 0.25);
    /// ```
    ///
    /// This will return a blue color with 25% opacity.
    pub fn alpha(&self, a: f32) -> Self {
        Hsla {
            h: self.h,
            s: self.s,
            l: self.l,
            a: a.clamp(0., 1.),
        }
    }
}

impl From<Rgba> for Hsla {
    fn from(color: Rgba) -> Self {
        let r = color.r;
        let g = color.g;
        let b = color.b;

        let max = r.max(g.max(b));
        let min = r.min(g.min(b));
        let delta = max - min;

        let l = (max + min) / 2.0;
        let s = if l == 0.0 || l == 1.0 {
            0.0
        } else if l < 0.5 {
            delta / (2.0 * l)
        } else {
            delta / (2.0 - 2.0 * l)
        };

        let h = if delta == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / delta).rem_euclid(6.0) / 6.0
        } else if max == g {
            ((b - r) / delta + 2.0) / 6.0
        } else {
            ((r - g) / delta + 4.0) / 6.0
        };

        Hsla {
            h,
            s,
            l,
            a: color.a,
        }
    }
}

impl JsonSchema for Hsla {
    fn schema_name() -> Cow<'static, str> {
        Rgba::schema_name()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Rgba::json_schema(generator)
    }
}

impl Serialize for Hsla {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        Rgba::from(*self).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Hsla {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Rgba::deserialize(deserializer)?.into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[repr(C)]
pub(crate) enum BackgroundTag {
    Solid = 0,
    LinearGradient = 1,
    PatternSlash = 2,
    Checkerboard = 3,
}

/// A color space for color interpolation.
///
/// References:
/// - <https://developer.mozilla.org/en-US/docs/Web/CSS/color-interpolation-method>
/// - <https://www.w3.org/TR/css-color-4/#typedef-color-space>
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[repr(C)]
pub enum ColorSpace {
    #[default]
    /// The sRGB color space.
    Srgb = 0,
    /// The Oklab color space.
    Oklab = 1,
}

impl Display for ColorSpace {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            ColorSpace::Srgb => write!(f, "sRGB"),
            ColorSpace::Oklab => write!(f, "Oklab"),
        }
    }
}

/// A background color, which can be either a solid color or a linear gradient.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[repr(C)]
pub struct Background {
    pub(crate) tag: BackgroundTag,
    pub(crate) color_space: ColorSpace,
    pub(crate) solid: Hsla,
    pub(crate) gradient_angle_or_pattern_height: f32,
    pub(crate) colors: [LinearColorStop; 2],
    /// Padding for alignment for repr(C) layout.
    pad: u32,
}

impl std::fmt::Debug for Background {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.tag {
            BackgroundTag::Solid => write!(f, "Solid({:?})", self.solid),
            BackgroundTag::LinearGradient => write!(
                f,
                "LinearGradient({}, {:?}, {:?})",
                self.gradient_angle_or_pattern_height, self.colors[0], self.colors[1]
            ),
            BackgroundTag::PatternSlash => write!(
                f,
                "PatternSlash({:?}, {})",
                self.solid, self.gradient_angle_or_pattern_height
            ),
            BackgroundTag::Checkerboard => write!(
                f,
                "Checkerboard({:?}, {})",
                self.solid, self.gradient_angle_or_pattern_height
            ),
        }
    }
}

impl Eq for Background {}
impl Default for Background {
    fn default() -> Self {
        Self {
            tag: BackgroundTag::Solid,
            solid: Hsla::default(),
            color_space: ColorSpace::default(),
            gradient_angle_or_pattern_height: 0.0,
            colors: [LinearColorStop::default(), LinearColorStop::default()],
            pad: 0,
        }
    }
}

/// Creates a hash pattern background
pub fn pattern_slash(color: impl Into<Hsla>, width: f32, interval: f32) -> Background {
    let width_scaled = (width * 255.0) as u32;
    let interval_scaled = (interval * 255.0) as u32;
    let height = ((width_scaled * 0xFFFF) + interval_scaled) as f32;

    Background {
        tag: BackgroundTag::PatternSlash,
        solid: color.into(),
        gradient_angle_or_pattern_height: height,
        ..Default::default()
    }
}

/// Creates a checkerboard pattern background
pub fn checkerboard(color: impl Into<Hsla>, size: f32) -> Background {
    Background {
        tag: BackgroundTag::Checkerboard,
        solid: color.into(),
        gradient_angle_or_pattern_height: size,
        ..Default::default()
    }
}

/// Creates a solid background color.
pub fn solid_background(color: impl Into<Hsla>) -> Background {
    Background {
        solid: color.into(),
        ..Default::default()
    }
}

/// Creates a LinearGradient background color.
///
/// The gradient line's angle of direction. A value of `0.` is equivalent to top; increasing values rotate clockwise from there.
///
/// The `angle` is in degrees value in the range 0.0 to 360.0.
///
/// <https://developer.mozilla.org/en-US/docs/Web/CSS/gradient/linear-gradient>
pub fn linear_gradient(
    angle: f32,
    from: impl Into<LinearColorStop>,
    to: impl Into<LinearColorStop>,
) -> Background {
    Background {
        tag: BackgroundTag::LinearGradient,
        gradient_angle_or_pattern_height: angle,
        colors: [from.into(), to.into()],
        ..Default::default()
    }
}

/// A color stop in a linear gradient.
///
/// <https://developer.mozilla.org/en-US/docs/Web/CSS/gradient/linear-gradient#linear-color-stop>
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[repr(C)]
pub struct LinearColorStop {
    /// The color of the color stop.
    pub color: Hsla,
    /// The percentage of the gradient, in the range 0.0 to 1.0.
    pub percentage: f32,
}

/// Creates a new linear color stop.
///
/// The percentage of the gradient, in the range 0.0 to 1.0.
pub fn linear_color_stop(color: impl Into<Hsla>, percentage: f32) -> LinearColorStop {
    LinearColorStop {
        color: color.into(),
        percentage,
    }
}

impl LinearColorStop {
    /// Returns a new color stop with the same color, but with a modified alpha value.
    pub fn opacity(&self, factor: f32) -> Self {
        Self {
            percentage: self.percentage,
            color: self.color.opacity(factor),
        }
    }
}

impl Background {
    /// Returns the solid color if this is a solid background, None otherwise.
    pub fn as_solid(&self) -> Option<Hsla> {
        if self.tag == BackgroundTag::Solid {
            Some(self.solid)
        } else {
            None
        }
    }

    /// Use specified color space for color interpolation.
    ///
    /// <https://developer.mozilla.org/en-US/docs/Web/CSS/color-interpolation-method>
    pub fn color_space(mut self, color_space: ColorSpace) -> Self {
        self.color_space = color_space;
        self
    }

    /// Returns a new background color with the same hue, saturation, and lightness, but with a modified alpha value.
    pub fn opacity(&self, factor: f32) -> Self {
        let mut background = *self;
        background.solid = background.solid.opacity(factor);
        background.colors = [
            self.colors[0].opacity(factor),
            self.colors[1].opacity(factor),
        ];
        background
    }

    /// Returns whether the background color is transparent.
    pub fn is_transparent(&self) -> bool {
        match self.tag {
            BackgroundTag::Solid => self.solid.is_transparent(),
            BackgroundTag::LinearGradient => self.colors.iter().all(|c| c.color.is_transparent()),
            BackgroundTag::PatternSlash => self.solid.is_transparent(),
            BackgroundTag::Checkerboard => self.solid.is_transparent(),
        }
    }
}

impl From<Hsla> for Background {
    fn from(value: Hsla) -> Self {
        Background {
            tag: BackgroundTag::Solid,
            solid: value,
            ..Default::default()
        }
    }
}

impl From<Rgba> for Background {
    fn from(value: Rgba) -> Self {
        Background {
            tag: BackgroundTag::Solid,
            solid: Hsla::from(value),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn css_oklch_parser_matches_colorjs_reference() {
        #[derive(serde::Deserialize)]
        struct Row {
            input: String,
            expected: [f64; 4],
        }
        #[derive(serde::Deserialize)]
        struct Reference {
            rows: Vec<Row>,
        }
        let reference: Reference = serde_json::from_str(include_str!(
            "color_parser_cases.json"
        ))
        .unwrap();
        for row in reference.rows {
            let color: Oklcha = row
                .input
                .parse()
                .unwrap_or_else(|e| panic!("{}: {e:#}", row.input));
            let actual = color.components();
            for index in [0, 1, 3] {
                assert!(
                    (actual[index] - row.expected[index]).abs() < 0.000002,
                    "{}: {:?} vs {:?}",
                    row.input,
                    actual,
                    row.expected
                );
            }
            if actual[1] > 0.00001 {
                let hue_error = (actual[2] - row.expected[2] + 180.).rem_euclid(360.) - 180.;
                assert!(
                    hue_error.abs() < 0.002,
                    "{}: {:?} vs {:?}",
                    row.input,
                    actual,
                    row.expected
                );
            }
            let encoded = serde_json::to_string(&row.input).unwrap();
            assert_eq!(serde_json::from_str::<Oklcha>(&encoded).unwrap(), color);
        }
    }
    #[test]
    fn css_oklch_parser_rejects_invalid_and_out_of_range_values() {
        for input in [
            "oklch(1.1 0 0)",
            "oklch(.5 -.1 0)",
            "oklch(.5 .1 0 / 101%)",
            "oklch(.5 .1 NaN)",
            "oklch(.5 .1 0 / -1)",
            "rgb(256 0 0)",
            "rgb(-1 0 0)",
            "rgb(100%, 0, 0)",
            "hsl(0 101% 50%)",
            "hsl(0, 10, 20)",
            "rgb(0 0 none)",
            "rgb(calc(1) 0 0)",
            "var(--primary)",
            "red",
            "color(display-p3 1 0 0)",
            "rgb(1. 0 0)",
            "rgb(0 0 0) trailing",
            "rgb(0 0 0 / .5 / .5)",
            "oklch(1,0,0)",
            "rgb (0 0 0)",
        ] {
            let error = input.parse::<Oklcha>().unwrap_err().to_string();
            assert!(error.contains(input), "{error}");
            assert!(
                error.contains("oklch") && error.contains("rgb") && error.contains("hsl"),
                "{error}"
            );
        }
        for input in [
            "oklch(.5 .1 1e308turn)",
            "oklch(.5 .1 1e308rad)",
            "hsl(-1e308grad 50% 50%)",
        ] {
            let color: Oklcha = input.parse().unwrap();
            assert!(color.components().iter().all(|v| v.is_finite()), "{input}");
        }
        for values in [
            [f64::NAN, 0., 0., 1.],
            [0.5, f64::INFINITY, 0., 1.],
            [0.5, 0., f64::NAN, 1.],
            [0.5, 0., 0., f64::INFINITY],
        ] {
            assert!(Oklcha::try_new(values[0], values[1], values[2], values[3]).is_err());
        }
    }

    #[test]
    fn oklch_preserves_canonical_neutral_mix_without_rgb_rounding() {
        let mixed = Oklcha::new(0.97, 0.0, 0.0, 1.0).mix(Oklcha::new(0.145, 0.0, 0.0, 1.0), 0.05);
        assert!((mixed.components()[0] - 0.92875).abs() < 1e-12);
        let result = mixed.to_rgba();
        let expected = 1.055 * 0.92875_f64.powf(3.0 / 2.4) - 0.055;
        assert!((f64::from(result.r) - expected).abs() < 1e-6);
        assert_eq!(result.r, result.g);
        assert_eq!(result.g, result.b);
    }

    #[test]
    fn oklch_mixes_shorter_hue_and_premultiplied_alpha() {
        let mixed = Oklcha::new(0.8, 0.1, 350.0, 0.8).mix(Oklcha::new(0.2, 0.3, 10.0, 0.2), 0.5);
        let values = mixed.components();
        for (value, expected) in values.into_iter().zip([0.68, 0.14, 0.0, 0.5]) {
            assert!((value - expected).abs() < 1e-12, "{values:?}");
        }
        let achromatic =
            Oklcha::new(0.8, 0.0, 180.0, 1.0).mix(Oklcha::new(0.5, 0.2, 30.0, 1.0), 0.5);
        assert_eq!(achromatic.components()[2], 30.0);
        let transparent = mixed.opacity(0.0).mix(mixed.opacity(0.0), 0.5).to_rgba();
        assert_eq!(transparent.a, 0.0);
    }

    #[test]
    fn oklch_roundtrips_srgb_and_maps_out_of_gamut_colors() {
        for hex in [0xff0000, 0x00ff00, 0x0000ff, 0xfafafa, 0x171717, 0x735a88] {
            let input = rgb(hex);
            let output = Oklcha::from(input).to_rgba();
            for (actual, expected) in [output.r, output.g, output.b]
                .into_iter()
                .zip([input.r, input.g, input.b])
            {
                assert!((actual - expected).abs() < 0.00001, "{hex:06x}: {output:?}");
            }
        }
        let red = Oklcha::from(rgb(0xff0000)).components();
        assert!((red[0] - 0.62795536).abs() < 1e-7);
        assert!((red[1] - 0.2576833).abs() < 1e-7);
        assert!((red[2] - 29.233885).abs() < 1e-5);
        let mapped = Oklcha::new(0.7, 0.4, 30.0, 0.5).to_rgba();
        assert!(
            [mapped.r, mapped.g, mapped.b]
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        );
        assert_eq!(mapped.a, 0.5);
    }

    #[test]
    fn test_deserialize_three_value_hex_to_rgba() {
        let actual: Rgba = serde_json::from_value(json!("#f09")).unwrap();

        assert_eq!(actual, rgba(0xff0099ff))
    }

    #[test]
    fn test_deserialize_four_value_hex_to_rgba() {
        let actual: Rgba = serde_json::from_value(json!("#f09f")).unwrap();

        assert_eq!(actual, rgba(0xff0099ff))
    }

    #[test]
    fn test_deserialize_six_value_hex_to_rgba() {
        let actual: Rgba = serde_json::from_value(json!("#ff0099")).unwrap();

        assert_eq!(actual, rgba(0xff0099ff))
    }

    #[test]
    fn test_deserialize_eight_value_hex_to_rgba() {
        let actual: Rgba = serde_json::from_value(json!("#ff0099ff")).unwrap();

        assert_eq!(actual, rgba(0xff0099ff))
    }

    #[test]
    fn test_deserialize_eight_value_hex_with_padding_to_rgba() {
        let actual: Rgba = serde_json::from_value(json!(" #f5f5f5ff   ")).unwrap();

        assert_eq!(actual, rgba(0xf5f5f5ff))
    }

    #[test]
    fn test_deserialize_eight_value_hex_with_mixed_case_to_rgba() {
        let actual: Rgba = serde_json::from_value(json!("#DeAdbEeF")).unwrap();

        assert_eq!(actual, rgba(0xdeadbeef))
    }

    #[test]
    fn test_background_solid() {
        let color = Hsla::from(rgba(0xff0099ff));
        let mut background = Background::from(color);
        assert_eq!(background.tag, BackgroundTag::Solid);
        assert_eq!(background.solid, color);

        assert_eq!(background.opacity(0.5).solid, color.opacity(0.5));
        assert!(!background.is_transparent());
        background.solid = hsla(0.0, 0.0, 0.0, 0.0);
        assert!(background.is_transparent());
    }

    #[test]
    fn test_background_linear_gradient() {
        let from = linear_color_stop(rgba(0xff0099ff), 0.0);
        let to = linear_color_stop(rgba(0x00ff99ff), 1.0);
        let background = linear_gradient(90.0, from, to);
        assert_eq!(background.tag, BackgroundTag::LinearGradient);
        assert_eq!(background.colors[0], from);
        assert_eq!(background.colors[1], to);

        assert_eq!(background.opacity(0.5).colors[0], from.opacity(0.5));
        assert_eq!(background.opacity(0.5).colors[1], to.opacity(0.5));
        assert!(!background.is_transparent());
        assert!(background.opacity(0.0).is_transparent());
    }

    #[test]
    fn test_rgba_alpha() {
        let color = Rgba {
            r: 0.2,
            g: 0.6,
            b: 1.0,
            a: 0.8,
        };

        assert_eq!(color.alpha(0.25).a, 0.25);
        assert_eq!(color.alpha(1.5).a, 1.0);
    }

    #[test]
    fn test_rgba_opacity() {
        let color = Rgba {
            r: 0.2,
            g: 0.6,
            b: 1.0,
            a: 0.8,
        };
        assert!((color.opacity(0.5).a - 0.4).abs() < 1e-6);
        assert_eq!(color.opacity(2.0).a, 0.8);
    }
}
