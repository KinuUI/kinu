pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::components::*;
    }
}

pub mod slider {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../registry/slider.rs"
    ));

    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../registry/tests/slider.rs"
    ));
}
