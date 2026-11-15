use gpui::{Hsla, Oklcha, Rgba};

/// The string representation emitted by a color picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorFormat {
    /// Three sRGB bytes, plus alpha when translucent.
    Hex,
    /// sRGB channels in 0..=255.
    Rgb,
    /// Hue in degrees and saturation/lightness percentages.
    Hsl,
    /// Perceptual lightness, chroma and hue.
    Oklch,
}

/// Invalid color input with its component or source text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorPickerError {
    message: String,
}
impl std::fmt::Display for ColorPickerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}
impl std::error::Error for ColorPickerError {}
impl ColorPickerError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// A caller-owned HSV color that retains hue at gray and black.
///
/// Values are not rounded when displayed or formatted. An explicitly edited
/// OKLCH hue is held separately from the actual sRGB color so later lightness
/// and chroma edits can use the stated angle after gamut clipping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorPickerValue {
    hue: f64,
    saturation: f64,
    value: f64,
    alpha: f64,
    oklch_hue: Option<f64>,
}
impl ColorPickerValue {
    /// Creates HSV plus alpha; finite angles wrap, retaining the 360 rail endpoint.
    pub fn try_new(
        hue: f64,
        saturation: f64,
        value: f64,
        alpha: f64,
    ) -> Result<Self, ColorPickerError> {
        Ok(Self {
            hue: hue_angle(hue)?,
            saturation: unit("HSV saturation", saturation)?,
            value: unit("HSV value", value)?,
            alpha: unit("Alpha", alpha)?,
            oklch_hue: None,
        })
    }

    /// Parses the GPUI-supported CSS color grammar without a fallback color.
    pub fn parse(source: &str) -> Result<Self, ColorPickerError> {
        let color = parse_css(source)?;
        let channels = clipped_oklch(color)?;
        let [hue, saturation, value] = rgb_to_hsv(channels);
        let mut result = Self::try_new(hue, saturation, value, color.components()[3])?;
        if is_oklch(source) {
            result.oklch_hue = Some(color.components()[2]);
        }
        Ok(result)
    }

    /// Replaces a whole CSS color, retaining the existing HSV hue for achromatic input.
    pub fn with_css(self, source: &str) -> Result<Self, ColorPickerError> {
        let color = parse_css(source)?;
        let mut result = self.with_channels(clipped_oklch(color)?, self.hue);
        result.alpha = color.components()[3];
        result.oklch_hue = if is_oklch(source) {
            Some(color.components()[2])
        } else {
            None
        };
        Ok(result)
    }

    /// Replaces the plane coordinates, clearing a stated OKLCH hue only when HSV hue changes.
    pub fn with_hsv(self, hue: f64, saturation: f64, value: f64) -> Result<Self, ColorPickerError> {
        let mut result = Self::try_new(hue, saturation, value, self.alpha)?;
        if result.hue == self.hue {
            result.oklch_hue = self.oklch_hue;
        }
        Ok(result)
    }

    /// Edits the hue rail, clearing stated OKLCH hue even when the angle is unchanged.
    pub fn with_hue(self, hue: f64) -> Result<Self, ColorPickerError> {
        Ok(Self {
            hue: hue_angle(hue)?,
            oklch_hue: None,
            ..self
        })
    }

    /// Changes transparency without changing either held hue.
    pub fn with_alpha(self, alpha: f64) -> Result<Self, ColorPickerError> {
        Ok(Self {
            alpha: unit("Alpha", alpha)?,
            ..self
        })
    }

    /// Replaces sRGB channels in 0..=255, retaining HSV hue when the result is achromatic.
    pub fn with_rgb(self, red: f64, green: f64, blue: f64) -> Result<Self, ColorPickerError> {
        let channels = [
            channel("Red", red)?,
            channel("Green", green)?,
            channel("Blue", blue)?,
        ];
        Ok(Self {
            oklch_hue: None,
            ..self.with_channels(channels, self.hue)
        })
    }

    /// Replaces HSL coordinates; saturation and lightness are in 0..=1.
    pub fn with_hsl(
        self,
        hue: f64,
        saturation: f64,
        lightness: f64,
    ) -> Result<Self, ColorPickerError> {
        let hue = hue_angle(hue)?;
        let saturation = unit("HSL saturation", saturation)?;
        let lightness = unit("HSL lightness", lightness)?;
        let color = Rgba::from(Hsla {
            h: (hue / 360.) as f32,
            s: saturation as f32,
            l: lightness as f32,
            a: self.alpha as f32,
        });
        let mut result = self.with_channels(
            [f64::from(color.r), f64::from(color.g), f64::from(color.b)],
            hue,
        );
        let old_hue = f64::from(self.hsla().h) * 360.;
        if (hue.rem_euclid(360.) - old_hue.rem_euclid(360.)).abs() > 0.0001 {
            result.oklch_hue = None;
        }
        Ok(result)
    }

    /// Edits the HSL hue channel and clears the stated OKLCH editing hue.
    pub fn with_hsl_hue(self, hue: f64) -> Result<Self, ColorPickerError> {
        let current = self.hsla();
        let mut result = self.with_hsl(hue, f64::from(current.s), f64::from(current.l))?;
        result.oklch_hue = None;
        Ok(result)
    }

    /// Edits OKLCH, clipping each sRGB channel as the picker reference does.
    ///
    /// This is an editing operation, distinct from the renderer's local-MINDE
    /// gamut mapping. The stated hue remains available through `oklch_hue`.
    pub fn with_oklch(
        self,
        lightness: f64,
        chroma: f64,
        hue: f64,
    ) -> Result<Self, ColorPickerError> {
        let color = Oklcha::try_new(lightness, chroma, hue, self.alpha).map_err(|error| {
            ColorPickerError::invalid(format!(
                "Invalid OKLCH edit ({lightness}, {chroma}, {hue}): {error:#}"
            ))
        })?;
        let mut result = self.with_channels(clipped_oklch(color)?, self.hue);
        result.oklch_hue = Some(hue_angle(hue)?);
        Ok(result)
    }

    /// HSV hue in degrees, including the retained 360 endpoint.
    pub fn hue(self) -> f64 {
        self.hue
    }
    /// HSV saturation in 0..=1.
    pub fn saturation(self) -> f64 {
        self.saturation
    }
    /// HSV brightness in 0..=1.
    pub fn value(self) -> f64 {
        self.value
    }
    /// Alpha in 0..=1.
    pub fn alpha(self) -> f64 {
        self.alpha
    }
    /// The stated OKLCH editing hue, or the actual color's current hue.
    pub fn oklch_hue(self) -> f64 {
        self.oklch_hue
            .unwrap_or_else(|| self.oklcha().components()[2])
    }

    /// The unrounded sRGB color used by GPUI painting.
    pub fn rgba(self) -> Rgba {
        let [r, g, b] = self.channels();
        Rgba {
            r: r as f32,
            g: g as f32,
            b: b as f32,
            a: self.alpha as f32,
        }
    }
    /// The actual sRGB color in HSL; held HSV hue remains separate.
    pub fn hsla(self) -> Hsla {
        self.rgba().into()
    }
    /// The actual sRGB color expressed as OKLCH; editing hue is separate.
    pub fn oklcha(self) -> Oklcha {
        self.rgba().into()
    }

    /// Formats the current color without reparsing or changing its precision.
    pub fn format(self, format: ColorFormat) -> String {
        let [r, g, b] = self.rounded_channels();
        let alpha = compact_decimal(self.alpha, 3);
        match format {
            ColorFormat::Hex if self.alpha < 1. => format!(
                "#{r:02x}{g:02x}{b:02x}{:02x}",
                (self.alpha * 255.).round() as u8
            ),
            ColorFormat::Hex => format!("#{r:02x}{g:02x}{b:02x}"),
            ColorFormat::Rgb if self.alpha < 1. => format!("rgba({r}, {g}, {b}, {alpha})"),
            ColorFormat::Rgb => format!("rgb({r}, {g}, {b})"),
            ColorFormat::Hsl => {
                let color = self.hsla();
                let h = (f64::from(color.h) * 360.).round();
                let s = (f64::from(color.s) * 100.).round();
                let l = (f64::from(color.l) * 100.).round();
                if self.alpha < 1. {
                    format!("hsla({h}, {s}%, {l}%, {alpha})")
                } else {
                    format!("hsl({h}, {s}%, {l}%)")
                }
            }
            ColorFormat::Oklch => {
                let [l, c, h, _] = self.oklcha().components();
                if self.alpha < 1. {
                    format!("oklch({:.1}% {c:.3} {h:.1} / {alpha})", l * 100.)
                } else {
                    format!("oklch({:.1}% {c:.3} {h:.1})", l * 100.)
                }
            }
        }
    }

    /// Rounded sRGB is the reference basis for numeric HSL and OKLCH edits.
    /// Painting and formatted HSL/OKLCH retain their original precision.
    pub(super) fn editing_color(self) -> Self {
        self.with_channels(
            self.rounded_channels()
                .map(|channel| f64::from(channel) / 255.),
            self.hue,
        )
    }

    fn rounded_channels(self) -> [u8; 3] {
        self.channels()
            .map(|channel| (channel * 255.).round() as u8)
    }

    fn channels(self) -> [f64; 3] {
        let c = self.value * self.saturation;
        let hue = self.hue.rem_euclid(360.) / 60.;
        let x = c * (1. - ((hue % 2.) - 1.).abs());
        let [r, g, b] = match hue.floor() as u8 {
            0 => [c, x, 0.],
            1 => [x, c, 0.],
            2 => [0., c, x],
            3 => [0., x, c],
            4 => [x, 0., c],
            _ => [c, 0., x],
        };
        let m = self.value - c;
        [r + m, g + m, b + m]
    }
    fn with_channels(self, channels: [f64; 3], achromatic_hue: f64) -> Self {
        let [hue, saturation, value] = rgb_to_hsv(channels);
        Self {
            hue: if saturation == 0. {
                achromatic_hue
            } else {
                hue
            },
            saturation,
            value,
            ..self
        }
    }
}

fn unit(name: &str, value: f64) -> Result<f64, ColorPickerError> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(ColorPickerError::invalid(format!(
            "{name} must be finite and in 0..=1, got {value}"
        )))
    }
}
fn channel(name: &str, value: f64) -> Result<f64, ColorPickerError> {
    if value.is_finite() && (0.0..=255.0).contains(&value) {
        Ok(value / 255.)
    } else {
        Err(ColorPickerError::invalid(format!(
            "{name} must be finite and in 0..=255, got {value}"
        )))
    }
}
fn hue_angle(value: f64) -> Result<f64, ColorPickerError> {
    if !value.is_finite() {
        return Err(ColorPickerError::invalid(format!(
            "Hue must be finite, got {value}"
        )));
    }
    Ok(if value == 360. {
        360.
    } else {
        value.rem_euclid(360.)
    })
}
fn parse_css(source: &str) -> Result<Oklcha, ColorPickerError> {
    source
        .parse::<Oklcha>()
        .map_err(|error| ColorPickerError::invalid(format!("Invalid color {source:?}: {error:#}")))
}
fn is_oklch(source: &str) -> bool {
    source
        .trim_start()
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("oklch("))
}
fn compact_decimal(value: f64, places: usize) -> String {
    let formatted = format!("{value:.places$}");
    if formatted.contains('.') {
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    } else {
        formatted
    }
}
fn rgb_to_hsv([r, g, b]: [f64; 3]) -> [f64; 3] {
    let maximum = r.max(g).max(b);
    let minimum = r.min(g).min(b);
    let delta = maximum - minimum;
    // GPUI colors cross an f32 sRGB boundary. Matrix round trips can leave
    // sub-ULP channel differences on a mathematically gray color; those do
    // not supply a stable hue to replace the caller's held angle.
    if delta <= maximum * 2. * f64::from(f32::EPSILON) {
        return [0., 0., maximum];
    }
    let sector = if maximum == r {
        (g - b) / delta
    } else if maximum == g {
        (b - r) / delta + 2.
    } else {
        (r - g) / delta + 4.
    };
    [(sector * 60.).rem_euclid(360.), delta / maximum, maximum]
}

// Picker edits intentionally clip individual RGB channels. GPUI's renderer
// instead maps out-of-gamut OKLCH perceptually, which would change this editor's
// channel results relative to its reference. CSS parsing still belongs to GPUI.
fn clipped_oklch(color: Oklcha) -> Result<[f64; 3], ColorPickerError> {
    let [l, c, h, _] = color.components();
    let a = c * h.to_radians().cos();
    let b = c * h.to_radians().sin();
    let ll = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let mm = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let ss = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let linear = if c == 0. {
        [l.powi(3); 3]
    } else {
        [
            4.0767416621 * ll - 3.3077115913 * mm + 0.2309699292 * ss,
            -1.2684380046 * ll + 2.6097574011 * mm - 0.3413193965 * ss,
            -0.0041960863 * ll - 0.7034186147 * mm + 1.7076147010 * ss,
        ]
    };
    if linear.iter().any(|value| !value.is_finite()) {
        return Err(ColorPickerError::invalid(format!(
            "OKLCH ({l}, {c}, {h}) overflows sRGB conversion"
        )));
    }
    Ok(linear.map(|value| {
        let encoded = if value <= 0.0031308 {
            value * 12.92
        } else {
            1.055 * value.powf(1. / 2.4) - 0.055
        };
        encoded.clamp(0., 1.)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(left: f64, right: f64) {
        assert!((left - right).abs() < 0.00001, "{left} != {right}");
    }

    #[test]
    fn hsv_primaries_and_rail_endpoint_are_exact() {
        for (hue, expected) in [
            (0., "#ff0000"),
            (60., "#ffff00"),
            (120., "#00ff00"),
            (180., "#00ffff"),
            (240., "#0000ff"),
            (300., "#ff00ff"),
            (360., "#ff0000"),
        ] {
            let color = ColorPickerValue::try_new(hue, 1., 1., 1.).unwrap();
            assert_eq!(color.hue(), hue);
            assert_eq!(color.format(ColorFormat::Hex), expected);
        }
        close(
            ColorPickerValue::try_new(-1., 1., 1., 1.).unwrap().hue(),
            359.,
        );
        close(
            ColorPickerValue::try_new(721., 1., 1., 1.).unwrap().hue(),
            1.,
        );
    }
    #[test]
    fn hsv_hue_survives_gray_black_and_external_gray() {
        let blue = ColorPickerValue::try_new(242., 1., 1., 1.).unwrap();
        let gray = blue.with_hsv(blue.hue(), 0., 0.5).unwrap();
        close(gray.hue(), 242.);
        close(gray.with_hsv(gray.hue(), 1., 0.).unwrap().hue(), 242.);
        close(blue.with_rgb(80., 80., 80.).unwrap().hue(), 242.);
        close(blue.with_css("#000").unwrap().hue(), 242.);
        close(blue.with_css("#808080").unwrap().hue(), 242.);
        close(blue.with_css("rgb(128 128 128)").unwrap().hue(), 242.);
        assert!((blue.with_css("#808081").unwrap().hue() - 240.).abs() < 0.01);
        assert!(blue.with_css("#808081").unwrap().saturation() > 0.);
        close(gray.with_hsl(123., 0., 0.5).unwrap().hue(), 123.);
    }
    #[test]
    fn stated_oklch_hue_survives_chroma_zero_and_alpha_edits() {
        let original = ColorPickerValue::parse("#6b97ff").unwrap();
        let gray = original.with_oklch(0.6, 0., 275.).unwrap();
        close(gray.oklch_hue(), 275.);
        let restored = gray.with_oklch(0.6, 0.1, gray.oklch_hue()).unwrap();
        close(restored.oklch_hue(), 275.);
        close(restored.with_alpha(0.2).unwrap().oklch_hue(), 275.);
        let plane = restored
            .with_hsv(
                restored.hue(),
                restored.saturation() * 0.5,
                restored.value(),
            )
            .unwrap();
        close(plane.oklch_hue(), 275.);
        assert_ne!(restored.with_rgb(255., 0., 0.).unwrap().oklch_hue(), 275.);
        assert_ne!(restored.with_hsv(100., 1., 1.).unwrap().oklch_hue(), 275.);
        let clipped = original.with_oklch(0.7, 0.4, 30.).unwrap();
        let actual_hue = clipped.oklcha().components()[2];
        close(
            clipped.with_hue(clipped.hue()).unwrap().oklch_hue(),
            actual_hue,
        );
        close(
            clipped
                .with_hsl_hue(f64::from(clipped.hsla().h) * 360.)
                .unwrap()
                .oklch_hue(),
            actual_hue,
        );
    }
    #[test]
    fn explicit_gamut_clipping_matches_reference_channels() {
        let color = ColorPickerValue::try_new(0., 1., 1., 1.)
            .unwrap()
            .with_oklch(0.7, 0.4, 30.)
            .unwrap();
        let rgb = color.rgba();
        close(f64::from(rgb.r), 1.);
        close(f64::from(rgb.g), 0.);
        close(f64::from(rgb.b), 0.);
        assert_ne!(rgb, Oklcha::new(0.7, 0.4, 30., 1.).to_rgba());
    }
    #[test]
    fn parser_reuses_css_grammar_and_reports_source() {
        for source in [
            "#39f",
            "#39f8",
            "#3399ff",
            "#3399ff88",
            "rgb(51 153 255 / 50%)",
            "rgba(51, 153, 255, 0.5)",
            "hsl(210deg 100% 60%)",
            "hsla(210, 100%, 60%, 0.5)",
            "oklch(70% 0.1 265 / 50%)",
        ] {
            let parsed = ColorPickerValue::parse(source).unwrap();
            assert!((0.0..=1.).contains(&parsed.value()));
        }
        for source in [
            "tomato",
            "#xyz",
            "rgb(256 0 0)",
            "var(--color)",
            "oklch(none 0 0)",
        ] {
            let error = ColorPickerValue::parse(source).unwrap_err().to_string();
            assert!(error.contains(source));
        }
    }
    #[test]
    fn invalid_components_do_not_produce_silent_clamps() {
        for value in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
            assert!(ColorPickerValue::try_new(0., value, 1., 1.).is_err());
            assert!(ColorPickerValue::try_new(0., 1., value, 1.).is_err());
            assert!(ColorPickerValue::try_new(0., 1., 1., value).is_err());
        }
        let value = ColorPickerValue::try_new(0., 1., 1., 1.).unwrap();
        assert!(value.with_rgb(256., 0., 0.).is_err());
        assert!(value.with_rgb(f64::NAN, 0., 0.).is_err());
        assert!(value.with_oklch(0.5, f64::MAX, 30.).is_err());
    }
    #[test]
    fn formatted_values_round_trip_at_their_declared_precision() {
        let color = ColorPickerValue::parse("#6b97ff80").unwrap();
        assert_eq!(color.format(ColorFormat::Hex), "#6b97ff80");
        assert_eq!(color.format(ColorFormat::Rgb), "rgba(107, 151, 255, 0.502)");
        for format in [
            ColorFormat::Hex,
            ColorFormat::Rgb,
            ColorFormat::Hsl,
            ColorFormat::Oklch,
        ] {
            let result = ColorPickerValue::parse(&color.format(format))
                .unwrap()
                .rgba();
            let expected = color.rgba();
            for (actual, expected) in [
                (result.r, expected.r),
                (result.g, expected.g),
                (result.b, expected.b),
                (result.a, expected.a),
            ] {
                assert!(
                    (actual - expected).abs() < 0.015,
                    "{format:?}: {actual} != {expected}"
                );
            }
        }
    }
    #[test]
    fn hsv_formats_match_executed_reference_cases() {
        // Expected strings were evaluated from the pinned Fluid function bodies.
        let cases = [
            (
                (0.0, 1.0, 1.0, 1.0),
                [
                    "#ff0000",
                    "rgb(255, 0, 0)",
                    "hsl(0, 100%, 50%)",
                    "oklch(62.8% 0.258 29.2)",
                ],
            ),
            (
                (60.0, 1.0, 1.0, 1.0),
                [
                    "#ffff00",
                    "rgb(255, 255, 0)",
                    "hsl(60, 100%, 50%)",
                    "oklch(96.8% 0.211 109.8)",
                ],
            ),
            (
                (120.0, 1.0, 1.0, 1.0),
                [
                    "#00ff00",
                    "rgb(0, 255, 0)",
                    "hsl(120, 100%, 50%)",
                    "oklch(86.6% 0.295 142.5)",
                ],
            ),
            (
                (180.0, 1.0, 1.0, 1.0),
                [
                    "#00ffff",
                    "rgb(0, 255, 255)",
                    "hsl(180, 100%, 50%)",
                    "oklch(90.5% 0.155 194.8)",
                ],
            ),
            (
                (240.0, 1.0, 1.0, 1.0),
                [
                    "#0000ff",
                    "rgb(0, 0, 255)",
                    "hsl(240, 100%, 50%)",
                    "oklch(45.2% 0.313 264.1)",
                ],
            ),
            (
                (300.0, 1.0, 1.0, 1.0),
                [
                    "#ff00ff",
                    "rgb(255, 0, 255)",
                    "hsl(300, 100%, 50%)",
                    "oklch(70.2% 0.322 328.4)",
                ],
            ),
            (
                (360.0, 1.0, 1.0, 1.0),
                [
                    "#ff0000",
                    "rgb(255, 0, 0)",
                    "hsl(0, 100%, 50%)",
                    "oklch(62.8% 0.258 29.2)",
                ],
            ),
            (
                (-60.0, 1.0, 1.0, 1.0),
                [
                    "#ff00ff",
                    "rgb(255, 0, 255)",
                    "hsl(300, 100%, 50%)",
                    "oklch(70.2% 0.322 328.4)",
                ],
            ),
            (
                (222.0, 0.0, 0.5, 1.0),
                [
                    "#808080",
                    "rgb(128, 128, 128)",
                    "hsl(0, 0%, 50%)",
                    "oklch(59.8% 0.000 89.9)",
                ],
            ),
            (
                (222.0, 1.0, 0.0, 1.0),
                [
                    "#000000",
                    "rgb(0, 0, 0)",
                    "hsl(0, 0%, 0%)",
                    "oklch(0.0% 0.000 0.0)",
                ],
            ),
            (
                (222.0, 0.58, 1.0, 0.5),
                [
                    "#6b97ff80",
                    "rgba(107, 151, 255, 0.5)",
                    "hsla(222, 100%, 71%, 0.5)",
                    "oklch(69.4% 0.160 265.0 / 0.5)",
                ],
            ),
            (
                (222.0, 0.58, 1.0, 0.0),
                [
                    "#6b97ff00",
                    "rgba(107, 151, 255, 0)",
                    "hsla(222, 100%, 71%, 0)",
                    "oklch(69.4% 0.160 265.0 / 0)",
                ],
            ),
            (
                (222.16216216216216, 0.5803921568627451, 1.0, 1.0),
                [
                    "#6b97ff",
                    "rgb(107, 151, 255)",
                    "hsl(222, 100%, 71%)",
                    "oklch(69.3% 0.161 265.2)",
                ],
            ),
        ];
        for ((h, s, v, a), expected) in cases {
            let color = ColorPickerValue::try_new(h, s, v, a).unwrap();
            for (format, expected) in [
                ColorFormat::Hex,
                ColorFormat::Rgb,
                ColorFormat::Hsl,
                ColorFormat::Oklch,
            ]
            .into_iter()
            .zip(expected)
            {
                assert_eq!(
                    color.format(format),
                    expected,
                    "HSV=({h}, {s}, {v}, {a}), {format:?}"
                );
            }
        }
    }
}
