pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod breadcrumb {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/breadcrumb.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/breadcrumb.rs"
                ));
            }
        }
    }
}

#[path = "../src/components/breadcrumb_anatomy.rs"]
mod anatomy;
#[path = "../src/components/breadcrumb.rs"]
mod basic;
#[path = "../src/components/breadcrumb_collapsed.rs"]
mod collapsed;
#[path = "../src/components/breadcrumb_compact.rs"]
mod compact;
#[path = "../src/components/breadcrumb_dropdown.rs"]
mod dropdown;
#[path = "../src/components/breadcrumb_dropdown_hover.rs"]
mod dropdown_hover;
#[path = "../src/components/breadcrumb_expand.rs"]
mod expand;
#[path = "../src/components/breadcrumb_icons.rs"]
mod icons;
#[path = "../src/components/breadcrumb_long.rs"]
mod long;
#[path = "../src/components/breadcrumb_overflow.rs"]
mod overflow;
#[path = "../src/components/breadcrumb_separator.rs"]
mod separator;

fn compiled<V: gpui::Render + 'static>(_: fn(&mut gpui::Context<V>) -> V) {}
#[test]
fn each_independent_preview_and_anatomy_compile_against_the_registry_contract() {
    compiled(basic::BreadcrumbPreview::new);
    compiled(compact::BreadcrumbCompactPreview::new);
    compiled(icons::BreadcrumbIconsPreview::new);
    compiled(separator::BreadcrumbSeparatorPreview::new);
    compiled(long::BreadcrumbLongPreview::new);
    compiled(overflow::BreadcrumbOverflowPreview::new);
    compiled(expand::BreadcrumbExpandPreview::new);
    compiled(dropdown::BreadcrumbDropdownPreview::new);
    compiled(dropdown_hover::BreadcrumbDropdownHoverPreview::new);
    compiled(collapsed::BreadcrumbCollapsedPreview::new);
    compiled(anatomy::FlowBreadcrumbAnatomy::new);
}

#[test]
fn displayed_sources_embed_the_complete_independent_files() {
    let gallery = include_str!("../src/components/mod.rs");
    let gallery = gallery
        .split("fn breadcrumb_docs()")
        .nth(1)
        .expect("breadcrumb documentation");
    for (file, source) in [
        ("breadcrumb.rs", include_str!("../src/components/breadcrumb.rs")),
        (
            "breadcrumb_compact.rs",
            include_str!("../src/components/breadcrumb_compact.rs"),
        ),
        (
            "breadcrumb_icons.rs",
            include_str!("../src/components/breadcrumb_icons.rs"),
        ),
        (
            "breadcrumb_separator.rs",
            include_str!("../src/components/breadcrumb_separator.rs"),
        ),
        (
            "breadcrumb_long.rs",
            include_str!("../src/components/breadcrumb_long.rs"),
        ),
        (
            "breadcrumb_expand.rs",
            include_str!("../src/components/breadcrumb_expand.rs"),
        ),
        (
            "breadcrumb_dropdown.rs",
            include_str!("../src/components/breadcrumb_dropdown.rs"),
        ),
        (
            "breadcrumb_dropdown_hover.rs",
            include_str!("../src/components/breadcrumb_dropdown_hover.rs"),
        ),
        (
            "breadcrumb_collapsed.rs",
            include_str!("../src/components/breadcrumb_collapsed.rs"),
        ),
        (
            "breadcrumb_overflow.rs",
            include_str!("../src/components/breadcrumb_overflow.rs"),
        ),
        (
            "breadcrumb_anatomy.rs",
            include_str!("../src/components/breadcrumb_anatomy.rs"),
        ),
    ] {
        assert!(
            gallery.contains(&format!("include_str!(\"{file}\")")),
            "full source missing for {file}"
        );
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/components")
            .join(file);
        assert_eq!(
            source,
            std::fs::read_to_string(path).expect("independent source file")
        );
        for line in source.lines().map(str::trim) {
            assert!(
                !line.starts_with("use crate::") || line.starts_with("use crate::ui::"),
                "gallery dependency in {file}: {line}"
            );
        }
        for forbidden in [
            "RenderingDemo",
            "PageTheme",
            "PreviewTheme",
            "debug_selector",
            "include_bytes!",
            "<svg",
        ] {
            assert!(
                !source.contains(forbidden),
                "non-copyable content in {file}: {forbidden}"
            );
        }
    }
}
