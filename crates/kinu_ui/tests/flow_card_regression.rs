#[path = "../../../registry/theme.rs"]
pub mod theme;

pub mod verification {
    pub fn install_theme(cx: &mut gpui::App) {
        crate::theme::install(cx).expect("Install the registry theme for Card regression tests");
    }
}

pub mod ui {
    pub mod icon {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../registry/icon.rs"
        ));
    }
    pub mod utils {
        pub mod motion {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/utils/motion.rs"
            ));
        }
        pub mod presentation {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/utils/presentation.rs"
            ));
        }
        pub mod hover {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/utils/hover.rs"
            ));
        }
    }
    pub mod components {
        pub mod card {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/card.rs"
            ));
        }
    }
}
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../registry/tests/card.rs"
));
