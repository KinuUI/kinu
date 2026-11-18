use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
struct Presets {
    color_names: Vec<String>,
}
#[derive(Deserialize)]
struct Manifest {
    items: Vec<Item>,
}
#[derive(Deserialize)]
struct SdkManifest { features: BTreeMap<String, Vec<String>> }
#[derive(Deserialize)]
struct Item {
    files: Vec<Source>,
}
#[derive(Deserialize)]
struct Source {
    source: String,
    bindings: Vec<Binding>,
}
#[derive(Deserialize)]
struct Binding {
    source: String,
}

/// Expands only declared distributable sources; development references never enter the binary.
fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"))
        .join("../../registry")
        .canonicalize()
        .expect("Registry directory");
    let manifest_path = root.join("registry.toml");
    let presets_path = root.join("generated/presets.json");
    let sdk_path = root.parent().expect("SDK root").join("crates/kinu_ui/Cargo.toml");
    println!("cargo:rerun-if-changed={}", sdk_path.display());
    let sdk: SdkManifest = toml::from_str(&fs::read_to_string(&sdk_path).expect("Kinu UI manifest"))
        .expect("Parse Kinu UI features");
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    println!("cargo:rerun-if-changed={}", presets_path.display());
    let manifest: Manifest =
        toml::from_str(&fs::read_to_string(&manifest_path).expect("Registry manifest"))
            .expect("Parse registry file declarations");
    let presets: Presets =
        serde_json::from_slice(&fs::read(&presets_path).expect("Generated preset metadata"))
            .expect("Parse preset metadata");
    let mut sources = BTreeSet::new();
    for item in manifest.items {
        for file in item.files {
            for template in
                std::iter::once(file.source).chain(file.bindings.into_iter().map(|b| b.source))
            {
                for color in &presets.color_names {
                    let source = template.replace("{base_color}", color);
                    assert!(!source.contains(['{', '}']), "Unresolved registry template: {source}");
                    assert!(Path::new(&source).components().all(|part| matches!(part, Component::Normal(_))), "Invalid registry path: {source}");
                    sources.insert(source);
                }
            }
        }
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(out.join("registry-files.json"), serde_json::to_vec(&sources).expect("Serialize registry inputs"))
        .expect("Write registry input list");
    let mut bundle = String::from("static BUNDLED_FILES: &[(&str, &[u8])] = &[\n");
    for source in sources {
        let disk = root
            .join(&source)
            .canonicalize()
            .unwrap_or_else(|e| panic!("Registry source {source}: {e}"));
        assert!(
            disk.starts_with(&root),
            "Registry source outside root: {source}"
        );
        println!("cargo:rerun-if-changed={}", disk.display());
        bundle.push_str(&format!("({source:?}, include_bytes!({disk:?})),\n"));
    }
    bundle.push_str("];\n");
    bundle.push_str("pub(crate) const KINU_UI_FEATURES: &[&str] = &[\n");
    for feature in sdk.features.keys() { bundle.push_str(&format!("{feature:?},\n")); }
    bundle.push_str("];\n");
    fs::write(out.join("registry_bundle.rs"), bundle).expect("Write registry bundle");
}
