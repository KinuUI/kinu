pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::components::*;
    }
}

#[path = "../src/components/button.rs"]
mod button;
#[path = "../src/components/radio_group_anatomy.rs"]
mod radio_group_anatomy;
#[path = "../src/components/tabs_active_label.rs"]
mod tabs_active_label;
#[path = "../src/components/tabs_icons.rs"]
mod tabs_icons;

fn accepts_preview<V: gpui::Render>(_: fn(&mut gpui::Context<V>) -> V) {}

#[test]
fn previews_compile_with_only_the_public_ui_modules() {
    accepts_preview(button::ButtonPreview::new);
    accepts_preview(radio_group_anatomy::anatomy);
    accepts_preview(tabs_active_label::TabsActiveLabelPreview::new);
    accepts_preview(tabs_icons::TabsIconsPreview::new);
}

#[test]
fn icon_previews_use_the_shared_assets_without_embedded_dependencies() {
    for (name, source) in [
        ("button", include_str!("../src/components/button.rs")),
        ("tabs_icons", include_str!("../src/components/tabs_icons.rs")),
        (
            "tabs_active_label",
            include_str!("../src/components/tabs_active_label.rs"),
        ),
        (
            "accordion",
            include_str!("../../../registry/accordion.rs"),
        ),
    ] {
        assert!(
            source.contains("crate::ui::icon::{Icon, IconName}"),
            "{name}"
        );
        assert!(source.contains(".stroke_width("), "{name}");
        for forbidden in ["<svg", "PathBuilder", "ISC License", "The MIT License"] {
            assert!(!source.contains(forbidden), "{name} contains {forbidden}");
        }
    }
}
