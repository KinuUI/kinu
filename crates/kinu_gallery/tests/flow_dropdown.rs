pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod dropdown {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/dropdown.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/dropdown.rs"
                ));
            }
        }
    }
}
#[path = "../src/components/dropdown_anatomy.rs"]
mod anatomy;
#[path = "../src/components/dropdown.rs"]
mod basic;
#[path = "../src/components/dropdown_submenus.rs"]
mod submenus;

#[test]
fn examples_and_anatomy_are_complete_render_views() {
    fn view<V: gpui::Render>(_: fn(&mut gpui::Context<V>) -> V) {}
    view(basic::DropdownPreview::new);
    view(submenus::DropdownSubmenusPreview::new);
    view(anatomy::FlowDropdownAnatomy::new);
}
