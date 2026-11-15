pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod input_group {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/input_group.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/input_group.rs"
                ));
            }
        }
    }
}
