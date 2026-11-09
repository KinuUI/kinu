use crate::theme::ThemePalette;
pub const STYLE_NAMES: [&str; 8] = [
    "nova", "vega", "maia", "lyra", "mira", "luma", "sera", "rhea",
];
pub const COLOR_NAMES: [&str; 7] = [
    "neutral", "stone", "zinc", "mauve", "olive", "mist", "taupe",
];
pub fn font(index: usize) -> &'static str {
    match index {
        0 => "Geist",
        1 => "Inter",
        2 => "Figtree",
        3 => "JetBrains Mono",
        4 => "Inter",
        5 => "Inter",
        6 => "Noto Sans",
        7 => "Inter",
        _ => panic!("Unknown style index {index}"),
    }
}
#[derive(Clone, Copy, Default)]
pub struct SelectedStyle(pub usize);
impl gpui::Global for SelectedStyle {}

pub fn select_style(index: usize, cx: &mut gpui::App) {
    assert!(index < STYLE_NAMES.len(), "Unknown style index {index}");
    cx.set_global(SelectedStyle(index));
    cx.refresh_windows();
}

pub fn palette(index: usize) -> ThemePalette {
    static PALETTES: std::sync::OnceLock<Vec<ThemePalette>> = std::sync::OnceLock::new();
    let palettes = PALETTES.get_or_init(|| vec![
crate::theme::load(concat!("radius = \"0.625rem\"\nfont-sans = \"Geist\"\nfont-mono = \"JetBrains Mono\"\n\n[light]\n", include_str!("generated/colors/neutral/light.toml"), "\n[dark]\n", include_str!("generated/colors/neutral/dark.toml")), "generated/colors/neutral").expect("Bundled neutral theme must parse"),
crate::theme::load(concat!("radius = \"0.625rem\"\nfont-sans = \"Geist\"\nfont-mono = \"JetBrains Mono\"\n\n[light]\n", include_str!("generated/colors/stone/light.toml"), "\n[dark]\n", include_str!("generated/colors/stone/dark.toml")), "generated/colors/stone").expect("Bundled stone theme must parse"),
crate::theme::load(concat!("radius = \"0.625rem\"\nfont-sans = \"Geist\"\nfont-mono = \"JetBrains Mono\"\n\n[light]\n", include_str!("generated/colors/zinc/light.toml"), "\n[dark]\n", include_str!("generated/colors/zinc/dark.toml")), "generated/colors/zinc").expect("Bundled zinc theme must parse"),
crate::theme::load(concat!("radius = \"0.625rem\"\nfont-sans = \"Geist\"\nfont-mono = \"JetBrains Mono\"\n\n[light]\n", include_str!("generated/colors/mauve/light.toml"), "\n[dark]\n", include_str!("generated/colors/mauve/dark.toml")), "generated/colors/mauve").expect("Bundled mauve theme must parse"),
crate::theme::load(concat!("radius = \"0.625rem\"\nfont-sans = \"Geist\"\nfont-mono = \"JetBrains Mono\"\n\n[light]\n", include_str!("generated/colors/olive/light.toml"), "\n[dark]\n", include_str!("generated/colors/olive/dark.toml")), "generated/colors/olive").expect("Bundled olive theme must parse"),
crate::theme::load(concat!("radius = \"0.625rem\"\nfont-sans = \"Geist\"\nfont-mono = \"JetBrains Mono\"\n\n[light]\n", include_str!("generated/colors/mist/light.toml"), "\n[dark]\n", include_str!("generated/colors/mist/dark.toml")), "generated/colors/mist").expect("Bundled mist theme must parse"),
crate::theme::load(concat!("radius = \"0.625rem\"\nfont-sans = \"Geist\"\nfont-mono = \"JetBrains Mono\"\n\n[light]\n", include_str!("generated/colors/taupe/light.toml"), "\n[dark]\n", include_str!("generated/colors/taupe/dark.toml")), "generated/colors/taupe").expect("Bundled taupe theme must parse"),
]);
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
