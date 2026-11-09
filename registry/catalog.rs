use crate::{
    styled_input::{InputBorder, InputChrome, InputStyle},
    theme::ThemePalette,
};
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
pub struct SelectedButtonStyle(pub usize);
impl gpui::Global for SelectedButtonStyle {}

pub fn select_style(index: usize, cx: &mut gpui::App) {
    assert!(index < STYLE_NAMES.len(), "Unknown style index {index}");
    cx.set_global(SelectedButtonStyle(index));
    cx.refresh_windows();
}

pub fn input_style(index: usize) -> InputStyle {
    match index {
        0 => InputStyle {
            height: 32.0,
            padding_x: 10.0,
            padding_y: 4.0,
            font_size: 14.0,
            line_height: 1.4285714285714286,
            radius_factor: 1.0,
            ring_width: 3.0,
            ring_alpha: 0.5,
            shadow: false,
            fill_light: 0.0,
            fill_dark: 0.3,
            disabled_fill_light: Some(0.5),
            disabled_fill_dark: Some(0.8),
            invalid_ring_light: 0.2,
            invalid_ring_dark: 0.4,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Input,
            chrome: InputChrome::Field,
        },
        1 => InputStyle {
            height: 36.0,
            padding_x: 10.0,
            padding_y: 4.0,
            font_size: 14.0,
            line_height: 1.4285714285714286,
            radius_factor: 0.8,
            ring_width: 3.0,
            ring_alpha: 0.5,
            shadow: true,
            fill_light: 0.0,
            fill_dark: 0.3,
            disabled_fill_light: None,
            disabled_fill_dark: None,
            invalid_ring_light: 0.2,
            invalid_ring_dark: 0.4,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Input,
            chrome: InputChrome::Field,
        },
        2 => InputStyle {
            height: 36.0,
            padding_x: 12.0,
            padding_y: 4.0,
            font_size: 14.0,
            line_height: 1.4285714285714286,
            radius_factor: 2.6,
            ring_width: 3.0,
            ring_alpha: 0.5,
            shadow: false,
            fill_light: 0.3,
            fill_dark: 0.3,
            disabled_fill_light: None,
            disabled_fill_dark: None,
            invalid_ring_light: 0.2,
            invalid_ring_dark: 0.4,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Input,
            chrome: InputChrome::Field,
        },
        3 => InputStyle {
            height: 32.0,
            padding_x: 10.0,
            padding_y: 4.0,
            font_size: 12.0,
            line_height: 1.3333333333333333,
            radius_factor: 0.0,
            ring_width: 1.0,
            ring_alpha: 0.5,
            shadow: false,
            fill_light: 0.0,
            fill_dark: 0.3,
            disabled_fill_light: Some(0.5),
            disabled_fill_dark: Some(0.8),
            invalid_ring_light: 0.2,
            invalid_ring_dark: 0.4,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Input,
            chrome: InputChrome::Field,
        },
        4 => InputStyle {
            height: 28.0,
            padding_x: 8.0,
            padding_y: 2.0,
            font_size: 12.0,
            line_height: 1.625,
            radius_factor: 0.8,
            ring_width: 2.0,
            ring_alpha: 0.3,
            shadow: false,
            fill_light: 0.2,
            fill_dark: 0.3,
            disabled_fill_light: None,
            disabled_fill_dark: None,
            invalid_ring_light: 0.2,
            invalid_ring_dark: 0.4,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Input,
            chrome: InputChrome::Field,
        },
        5 => InputStyle {
            height: 36.0,
            padding_x: 12.0,
            padding_y: 4.0,
            font_size: 14.0,
            line_height: 1.4285714285714286,
            radius_factor: 2.2,
            ring_width: 3.0,
            ring_alpha: 0.3,
            shadow: false,
            fill_light: 0.5,
            fill_dark: 0.5,
            disabled_fill_light: None,
            disabled_fill_dark: None,
            invalid_ring_light: 0.2,
            invalid_ring_dark: 0.4,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Transparent,
            chrome: InputChrome::Field,
        },
        6 => InputStyle {
            height: 40.0,
            padding_x: 0.0,
            padding_y: 4.0,
            font_size: 14.0,
            line_height: 1.4285714285714286,
            radius_factor: 0.0,
            ring_width: 0.0,
            ring_alpha: 0.0,
            shadow: false,
            fill_light: 0.0,
            fill_dark: 0.0,
            disabled_fill_light: None,
            disabled_fill_dark: None,
            invalid_ring_light: 0.0,
            invalid_ring_dark: 0.0,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Transparent,
            chrome: InputChrome::Underline,
        },
        7 => InputStyle {
            height: 32.0,
            padding_x: 10.0,
            padding_y: 4.0,
            font_size: 14.0,
            line_height: 1.4285714285714286,
            radius_factor: 1.8,
            ring_width: 3.0,
            ring_alpha: 0.3,
            shadow: false,
            fill_light: 0.5,
            fill_dark: 0.5,
            disabled_fill_light: None,
            disabled_fill_dark: None,
            invalid_ring_light: 0.2,
            invalid_ring_dark: 0.4,
            invalid_border_light: 1.0,
            invalid_border_dark: 0.5,
            border: InputBorder::Transparent,
            chrome: InputChrome::Field,
        },
        _ => panic!("Unknown style index {index}"),
    }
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
