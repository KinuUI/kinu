use gpui::{Background, Fill, Hsla, Oklcha, Rgba, Window};
use kinu_ui::ColorScheme;
use std::borrow::Cow;

/// Inherited size for icons without an explicit size; shared by styled components.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconSize(pub f32);

/// One editable OKLCH value, converted only when a drawing API needs a color.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(transparent)]
pub struct ThemeColor(pub Oklcha);
impl ThemeColor {
    pub fn opacity(self, opacity: f32) -> Hsla {
        Hsla::from(self).opacity(opacity)
    }
}
impl From<Oklcha> for ThemeColor {
    fn from(value: Oklcha) -> Self {
        Self(value)
    }
}
impl From<ThemeColor> for Hsla {
    fn from(value: ThemeColor) -> Self {
        value.0.into()
    }
}
impl From<ThemeColor> for Rgba {
    fn from(value: ThemeColor) -> Self {
        value.0.into()
    }
}
impl From<ThemeColor> for Fill {
    fn from(value: ThemeColor) -> Self {
        Hsla::from(value).into()
    }
}
impl From<ThemeColor> for Background {
    fn from(value: ThemeColor) -> Self {
        Hsla::from(value).into()
    }
}

/// Semantic color, radius and font tokens owned by the application.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Theme {
    pub background: ThemeColor,
    pub foreground: ThemeColor,
    pub card: ThemeColor,
    pub card_foreground: ThemeColor,
    pub popover: ThemeColor,
    pub popover_foreground: ThemeColor,
    pub primary: ThemeColor,
    pub primary_foreground: ThemeColor,
    pub secondary: ThemeColor,
    pub secondary_foreground: ThemeColor,
    pub muted: ThemeColor,
    pub muted_foreground: ThemeColor,
    pub accent: ThemeColor,
    pub accent_foreground: ThemeColor,
    pub destructive: ThemeColor,
    pub border: ThemeColor,
    pub input: ThemeColor,
    pub ring: ThemeColor,
    pub chart_1: ThemeColor,
    pub chart_2: ThemeColor,
    pub chart_3: ThemeColor,
    pub chart_4: ThemeColor,
    pub chart_5: ThemeColor,
    pub sidebar: ThemeColor,
    pub sidebar_foreground: ThemeColor,
    pub sidebar_primary: ThemeColor,
    pub sidebar_primary_foreground: ThemeColor,
    pub sidebar_accent: ThemeColor,
    pub sidebar_accent_foreground: ThemeColor,
    pub sidebar_border: ThemeColor,
    pub sidebar_ring: ThemeColor,
    #[serde(deserialize_with = "deserialize_radius")]
    pub radius: f32,
    #[serde(deserialize_with = "deserialize_font")]
    pub font_sans: gpui::SharedString,
    #[serde(deserialize_with = "deserialize_font")]
    pub font_mono: gpui::SharedString,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ThemePalette {
    pub light: Theme,
    pub dark: Theme,
}
impl ThemePalette {
    pub fn with_font_sans(self, font: &'static str) -> Self {
        let font: gpui::SharedString = font.into();
        Self {
            light: Theme {
                font_sans: font.clone(),
                ..self.light
            },
            dark: Theme {
                font_sans: font.clone(),
                ..self.dark
            },
        }
    }
    /// Reads the application-owned palette installed before opening windows.
    pub fn current(cx: &gpui::App) -> &Self {
        cx.try_global::<Self>()
            .expect("No theme installed; call theme::install(cx) once at application startup")
    }
    /// Replaces the application palette and refreshes cached views in every window.
    pub fn apply(self, cx: &mut gpui::App) {
        cx.set_global(self);
        cx.refresh_windows();
    }
}
impl Theme {
    pub fn current(window: &Window, cx: &gpui::App) -> Self {
        let palette = ThemePalette::current(cx);
        match ColorScheme::current(window, cx) {
            ColorScheme::Light => palette.light.clone(),
            ColorScheme::Dark => palette.dark.clone(),
        }
    }
    pub fn radius_sm(&self) -> f32 {
        self.radius * 0.6
    }
    pub fn radius_md(&self) -> f32 {
        self.radius * 0.8
    }
    pub fn radius_lg(&self) -> f32 {
        self.radius
    }
    pub fn radius_xl(&self) -> f32 {
        self.radius * 1.4
    }
    pub fn radius_2xl(&self) -> f32 {
        self.radius * 1.8
    }
    pub fn radius_3xl(&self) -> f32 {
        self.radius * 2.2
    }
    pub fn radius_4xl(&self) -> f32 {
        self.radius * 2.6
    }
    pub fn secondary_hover(&self) -> Hsla {
        self.secondary.0.mix(self.foreground.0, 0.05).into()
    }
}
#[derive(Clone, Copy, Debug)]
enum ThemeOrigin {
    Header,
    Palette,
}
#[derive(Clone, Debug)]
struct ThemeLocation {
    origin: ThemeOrigin,
    span: std::ops::Range<usize>,
    token: String,
    value: String,
}
#[derive(Debug)]
struct ThemeReadError {
    message: String,
    location: Option<ThemeLocation>,
}
impl std::fmt::Display for ThemeReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ThemeReadError {}
impl serde::de::Error for ThemeReadError {
    fn custom<T: std::fmt::Display>(message: T) -> Self {
        Self {
            message: message.to_string(),
            location: None,
        }
    }
}
struct ThemeField {
    origin: ThemeOrigin,
    name: String,
    key_span: std::ops::Range<usize>,
    value: toml::Spanned<toml::Value>,
}
/// Source locations exist only during decoding; the installed palette contains typed fields.
struct ThemeFields(Vec<ThemeField>);
impl<'de> serde::Deserialize<'de> for ThemeFields {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldsVisitor;
        impl<'de> serde::de::Visitor<'de> for FieldsVisitor {
            type Value = ThemeFields;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a table of typed theme tokens")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut fields = Vec::new();
                while let Some(key) = map.next_key::<toml::Spanned<String>>()? {
                    let span = key.span();
                    fields.push(ThemeField {
                        origin: ThemeOrigin::Palette,
                        name: key.into_inner(),
                        key_span: span,
                        value: map.next_value()?,
                    });
                }
                Ok(ThemeFields(fields))
            }
        }
        deserializer.deserialize_map(FieldsVisitor)
    }
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct ThemeFile {
    radius: toml::Spanned<String>,
    font_sans: toml::Spanned<String>,
    font_mono: toml::Spanned<String>,
    light: toml::Spanned<ThemeFields>,
    dark: toml::Spanned<ThemeFields>,
}
struct ThemeFieldsAccess {
    fields: std::vec::IntoIter<ThemeField>,
    current: Option<ThemeField>,
}
impl<'de> serde::de::MapAccess<'de> for ThemeFieldsAccess {
    type Error = ThemeReadError;
    fn next_key_seed<S: serde::de::DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<Option<S::Value>, Self::Error> {
        let Some(field) = self.fields.next() else {
            return Ok(None);
        };
        let location = ThemeLocation {
            origin: field.origin,
            span: field.key_span.clone(),
            token: field.name.clone(),
            value: field.value.get_ref().to_string(),
        };
        let result = seed
            .deserialize(serde::de::value::StringDeserializer::<ThemeReadError>::new(
                field.name.clone(),
            ))
            .map(Some)
            .map_err(|error| ThemeReadError {
                message: format!("{}; add this token as a field of theme.rs Theme and provide its value in theme.toml", error.message),
                location: Some(location),
            });
        self.current = Some(field);
        result
    }
    fn next_value_seed<S: serde::de::DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<S::Value, Self::Error> {
        let field = self.current.take().ok_or_else(|| ThemeReadError {
            message: "Theme decoder requested a value before its key".into(),
            location: None,
        })?;
        let location = ThemeLocation {
            origin: field.origin,
            span: field.value.span(),
            token: field.name,
            value: field.value.get_ref().to_string(),
        };
        seed.deserialize(field.value.into_inner())
            .map_err(|error| ThemeReadError {
                message: error.to_string(),
                location: Some(location),
            })
    }
}
fn theme_error(
    source: &str,
    filename: &str,
    table: &str,
    message: &str,
    location: &ThemeLocation,
) -> ThemeReadError {
    let prefix = &source[..location.span.start];
    let table = match location.origin {
        ThemeOrigin::Header => "root",
        ThemeOrigin::Palette => table,
    };
    let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .expect("A source prefix has one line")
        .chars()
        .count()
        + 1;
    let source_line = source
        .split('\n')
        .nth(line - 1)
        .expect("Source location is in the input");
    ThemeReadError {
        message: format!(
            "{filename}:{line}:{column}: table={table}, token={}, value={}: {message}; source={source_line:?}",
            location.token, location.value
        ),
        location: None,
    }
}
fn decode_theme(
    fields: toml::Spanned<ThemeFields>,
    common: [(&str, &toml::Spanned<String>); 3],
    source: &str,
    filename: &str,
    table: &str,
) -> gpui::Result<Theme> {
    let table_span = fields.span();
    let mut fields = fields.into_inner().0;
    for (name, value) in common {
        fields.push(ThemeField {
            origin: ThemeOrigin::Header,
            name: name.into(),
            key_span: value.span(),
            value: toml::Spanned::new(value.span(), toml::Value::String(value.get_ref().clone())),
        });
    }
    let access = ThemeFieldsAccess {
        fields: fields.into_iter(),
        current: None,
    };
    Ok(
        <Theme as serde::Deserialize>::deserialize(serde::de::value::MapAccessDeserializer::new(
            access,
        ))
        .map_err(|error| {
            let location = match error.location {
                Some(location) => location,
                None => ThemeLocation {
                    origin: ThemeOrigin::Palette,
                    span: table_span,
                    token: error.message.clone(),
                    value: "<missing>".into(),
                },
            };
            theme_error(source, filename, table, &error.message, &location)
        })?,
    )
}
/// Parses one complete, application-owned theme without defaults or a token dictionary.
pub fn load(source: &str, filename: &str) -> gpui::Result<ThemePalette> {
    let document: ThemeFile = toml::from_str(source).map_err(|error: toml::de::Error| {
        let span = match error.span() {
            Some(span) => span,
            None => 0..0,
        };
        let value = &source[span.clone()];
        theme_error(
            source,
            filename,
            "root",
            error.message(),
            &ThemeLocation {
                origin: ThemeOrigin::Header,
                span,
                token: error.message().into(),
                value: value.into(),
            },
        )
    })?;
    let common = [
        ("radius", &document.radius),
        ("font-sans", &document.font_sans),
        ("font-mono", &document.font_mono),
    ];
    Ok(ThemePalette {
        light: decode_theme(document.light, common, source, filename, "light")?,
        dark: decode_theme(document.dark, common, source, filename, "dark")?,
    })
}
fn deserialize_radius<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    let input = <String as serde::Deserialize>::deserialize(deserializer)?;
    let normalized = input.trim().to_ascii_lowercase();
    let (number, scale) = if let Some(number) = normalized.strip_suffix("rem") {
        (number, 16.)
    } else if let Some(number) = normalized.strip_suffix("px") {
        (number, 1.)
    } else {
        return Err(serde::de::Error::custom(format!(
            "Invalid radius {input:?}; expected a nonnegative rem or px length"
        )));
    };
    let number = number.parse::<f64>().map_err(|error| {
        serde::de::Error::custom(format!(
            "Invalid radius {input:?}: {error}; expected a nonnegative rem or px length"
        ))
    })?;
    let pixels = (number * scale) as f32;
    if !number.is_finite() || number < 0. || !pixels.is_finite() {
        return Err(serde::de::Error::custom(format!(
            "Invalid radius {input:?}; length must be finite and nonnegative"
        )));
    }
    Ok(pixels)
}
fn deserialize_font<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<gpui::SharedString, D::Error> {
    let font = <String as serde::Deserialize>::deserialize(deserializer)?;
    if font.trim().is_empty() {
        return Err(serde::de::Error::custom(
            "Font name must be a nonempty string",
        ));
    }
    Ok(font.into())
}
impl gpui::Global for ThemePalette {}
/// Registers the embedded, application-owned palette and its bundled font faces once at startup.
pub fn install(cx: &mut gpui::App) -> gpui::Result<()> {
    let palette = load(include_str!("theme.toml"), "theme.toml")?;
    cx.text_system().add_fonts(font_bytes())?;
    palette.apply(cx);
    Ok(())
}

/// Register these faces once before opening the application's windows.
pub fn font_bytes() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(include_bytes!("fonts/Sans-400.ttf")),
        Cow::Borrowed(include_bytes!("fonts/Sans-500.ttf")),
        Cow::Borrowed(include_bytes!("fonts/Sans-600.ttf")),
        Cow::Borrowed(include_bytes!("fonts/Sans-700.ttf")),
        Cow::Borrowed(include_bytes!("fonts/Mono-400.ttf")),
        Cow::Borrowed(include_bytes!("fonts/Mono-500.ttf")),
        Cow::Borrowed(include_bytes!("fonts/Mono-600.ttf")),
        Cow::Borrowed(include_bytes!("fonts/Mono-700.ttf")),
    ]
}
