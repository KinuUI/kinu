use super::{ApiEntry, ComponentDocs, PreviewDefinition, PreviewFrame, preview_view};

pub(super) fn scroll_fade_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add scroll-fade"),
        manual: Some("utility-scroll-fade"),
        summary: "Fade overflowing content at the edges of its scroll viewport.",
        guidelines: &[
            "Apply the fade to the viewport that owns the scrolling content.",
            "Keep the surrounding background, border, shadow, and scrollbar outside the mask.",
            "Use ScrollFade::new to choose a band length for either axis.",
        ],
        anatomy: include_str!("components/scroll_fade_anatomy.rs"),
        api: &[
            ApiEntry {
                name: "scroll_fade(axis)", value_type: "ScrollFade", default: "48px",
                description: "Creates a scroll-aware fade for the chosen axis.",
            },
            ApiEntry {
                name: "ScrollFade::new(axis, length)", value_type: "Axis, Pixels", default: "Required",
                description: "Sets a fixed band whose opacity follows the distance to each edge.",
            },
            ApiEntry {
                name: "ScrollFade::overflow_extent(axis, length)", value_type: "Axis, Pixels", default: "Required",
                description: "Grows the transparent band as the viewport moves away from an edge.",
            },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview", title: "Default", description: "",
                max_width: 320.0, source: include_str!("components/scroll_fade.rs"),
                create: |window, cx| preview_view("utility-scroll_fade", |_| kinu_gallery_components::scroll_fade::ScrollFadePreview::new(), window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "scroll-fade-short", title: "No overflow", description: "",
                max_width: 320.0, source: include_str!("components/scroll_fade_short.rs"),
                create: |window, cx| preview_view("utility-scroll_fade_short", |_| kinu_gallery_components::scroll_fade_short::ShortScrollFadePreview::new(), window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "scroll-fade-horizontal", title: "Horizontal", description: "",
                max_width: 480.0, source: include_str!("components/scroll_fade_horizontal.rs"),
                create: |window, cx| preview_view("utility-scroll_fade_horizontal", |_| kinu_gallery_components::scroll_fade_horizontal::HorizontalScrollFadePreview::new(), window, cx),
            },
        ],
    }
}

pub(super) fn shimmer_docs() -> &'static ComponentDocs {
    &ComponentDocs {
        installation: Some("cargo kinu add shimmer"),
        manual: Some("utility-shimmer"),
        summary: "Add a moving highlight to text while preserving its typography and layout.",
        guidelines: &[
            "Set the base color with the normal text color styles.",
            "Use color, duration, spread, and angle to customize the highlight.",
            "Reduced motion renders ordinary text without the moving highlight.",
        ],
        anatomy: include_str!("components/shimmer_anatomy.rs"),
        api: &[
            ApiEntry { name: "Shimmer::new(id, text)", value_type: "ElementId, SharedString", default: "Required", description: "Uses native text layout and inherits surrounding typography." },
            ApiEntry { name: "duration", value_type: "Duration", default: "2 seconds", description: "Sets the duration of one linear pass." },
            ApiEntry { name: "color", value_type: "Hsla", default: "Derived from current text color", description: "Overrides the highlight color." },
            ApiEntry { name: "spread", value_type: "Pixels or fraction", default: "3ch + 40px", description: "Sets the moving band's half-width." },
            ApiEntry { name: "angle", value_type: "f32", default: "20 degrees", description: "Tilts the moving band." },
            ApiEntry { name: "once / reverse / enabled", value_type: "bool", default: "false / false / true", description: "Controls repetition, travel direction, and animation." },
            ApiEntry { name: "direction", value_type: "kinu_ui::Direction", default: "Ltr", description: "Reverses the pass in right-to-left content." },
        ],
        example: None,
        previews: &[
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "main-preview", title: "Default", description: "",
                max_width: 416., source: include_str!("components/shimmer.rs"),
                create: |window, cx| preview_view("utility-shimmer", |_| kinu_gallery_components::shimmer::ShimmerPreview::new(), window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "shimmer-color", title: "Color", description: "",
                max_width: 416., source: include_str!("components/shimmer_color.rs"),
                create: |window, cx| preview_view("utility-shimmer_color", |_| kinu_gallery_components::shimmer_color::ColorShimmerPreview::new(), window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "shimmer-duration", title: "Duration", description: "",
                max_width: 416., source: include_str!("components/shimmer_duration.rs"),
                create: |window, cx| preview_view("utility-shimmer_duration", |_| kinu_gallery_components::shimmer_duration::DurationShimmerPreview::new(), window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "shimmer-reverse", title: "Reverse", description: "",
                max_width: 416., source: include_str!("components/shimmer_reverse.rs"),
                create: |window, cx| preview_view("utility-shimmer_reverse", |_| kinu_gallery_components::shimmer_reverse::ReverseShimmerPreview::new(), window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "shimmer-once", title: "Play once", description: "",
                max_width: 416., source: include_str!("components/shimmer_once.rs"),
                create: |window, cx| preview_view("utility-shimmer_once", |_| kinu_gallery_components::shimmer_once::OnceShimmerPreview::new(), window, cx),
            },
            PreviewDefinition {
                frame: PreviewFrame::Standard,
                id: "shimmer-disabled", title: "Disabled", description: "",
                max_width: 416., source: include_str!("components/shimmer_disabled.rs"),
                create: |window, cx| preview_view("utility-shimmer_disabled", |_| kinu_gallery_components::shimmer_disabled::DisabledShimmerPreview::new(), window, cx),
            },
        ],
    }
}
