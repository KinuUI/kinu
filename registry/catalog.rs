use crate::theme::ThemePalette;
pub const COLOR_NAMES: [&str; 7] = [
    "neutral", "stone", "zinc", "mauve", "olive", "mist", "taupe",
];
/// Applies a color preset while retaining the application's shared presentation settings.
fn preset_palette(
    base: &ThemePalette,
    document: &toml::Table,
    name: &str,
    light: &str,
    dark: &str,
) -> ThemePalette {
    let mut document = document.clone();
    for (scheme, source) in [("light", light), ("dark", dark)] {
        let preset: toml::Table = toml::from_str(source).expect("Bundled color tokens must parse");
        let target = document.get_mut(scheme).and_then(toml::Value::as_table_mut)
            .expect("Bundled theme must contain both color schemes");
        for (key, value) in preset {
            assert!(target.contains_key(&key), "Unknown preset color token {scheme}.{key}");
            target.insert(key, value);
        }
    }
    let source = toml::to_string(&document).expect("Bundled theme document must serialize");
    let colors = crate::theme::load(&source, &format!("generated/colors/{name}"))
        .expect("Bundled color preset must satisfy the shared theme schema");
    ThemePalette {
        light: colors.light,
        dark: colors.dark,
        ..base.clone()
    }
}

pub fn palette(index: usize) -> ThemePalette {
    static PALETTES: std::sync::OnceLock<Vec<ThemePalette>> = std::sync::OnceLock::new();
    let palettes = PALETTES.get_or_init(|| {
        let source = include_str!("theme.toml");
        let base =
            crate::theme::load(source, "theme.toml").expect("Bundled application theme must parse");
        let document = toml::from_str::<toml::Table>(source)
            .expect("Bundled application theme document must parse");
        COLOR_NAMES
            .iter()
            .map(|name| {
                let (light, dark) = match *name {
                    "neutral" => (
                        include_str!("generated/colors/neutral/light.toml"),
                        include_str!("generated/colors/neutral/dark.toml"),
                    ),
                    "stone" => (
                        include_str!("generated/colors/stone/light.toml"),
                        include_str!("generated/colors/stone/dark.toml"),
                    ),
                    "zinc" => (
                        include_str!("generated/colors/zinc/light.toml"),
                        include_str!("generated/colors/zinc/dark.toml"),
                    ),
                    "mauve" => (
                        include_str!("generated/colors/mauve/light.toml"),
                        include_str!("generated/colors/mauve/dark.toml"),
                    ),
                    "olive" => (
                        include_str!("generated/colors/olive/light.toml"),
                        include_str!("generated/colors/olive/dark.toml"),
                    ),
                    "mist" => (
                        include_str!("generated/colors/mist/light.toml"),
                        include_str!("generated/colors/mist/dark.toml"),
                    ),
                    "taupe" => (
                        include_str!("generated/colors/taupe/light.toml"),
                        include_str!("generated/colors/taupe/dark.toml"),
                    ),
                    _ => panic!("Unknown bundled color preset {name}"),
                };
                preset_palette(&base, &document, name, light, dark)
            })
            .collect()
    });
    palettes.get(index).expect("Known palette index").clone()
}

pub fn font_bytes() -> Vec<std::borrow::Cow<'static, [u8]>> {
    vec![
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/geist/static/Geist-400.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/geist/static/Geist-500.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/geist/static/Geist-600.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/geist/static/Geist-700.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/inter/static/Inter-400.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/inter/static/Inter-500.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/inter/static/Inter-600.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("assets/fonts/inter/static/Inter-700.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/figtree/static/Figtree-400.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/figtree/static/Figtree-500.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/figtree/static/Figtree-600.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/figtree/static/Figtree-700.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/jetbrainsmono/static/JetBrainsMono-400.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/jetbrainsmono/static/JetBrainsMono-500.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/jetbrainsmono/static/JetBrainsMono-600.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/jetbrainsmono/static/JetBrainsMono-700.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/notosans/static/NotoSans-400.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/notosans/static/NotoSans-500.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/notosans/static/NotoSans-600.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "assets/fonts/notosans/static/NotoSans-700.ttf"
        )),
    ]
}
