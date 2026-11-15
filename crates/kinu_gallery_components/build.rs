use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
struct Manifest {
    items: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    name: String,
    files: Vec<RegistryFile>,
}
#[derive(Deserialize)]
struct RegistryFile {
    source: PathBuf,
    target: String,
    destination: PathBuf,
    kind: String,
}

fn public_name(name: &str) -> Option<String> {
    if let Some(name) = name.strip_prefix("utility-") {
        return Some(name.into());
    }
    let name = name.strip_prefix("component-")?;
    if matches!(name, "foundation" | "input-surface" | "selection" | "table-style") {
        return None;
    }
    Some(if name == "dropdown" {
        "dropdown-menu".into()
    } else {
        name.into()
    })
}

fn write_source(root: &Path, relative: &Path, source: &str) {
    let output = root.join(relative);
    fs::create_dir_all(output.parent().expect("Generated source parent"))
        .expect("Create generated source directory");
    if output.exists() {
        let existing = fs::read_to_string(&output)
            .unwrap_or_else(|error| panic!("Read generated source {}: {error}", output.display()));
        if existing == source {
            return;
        }
    }
    fs::write(&output, source)
        .unwrap_or_else(|error| panic!("Write generated source {}: {error}", output.display()));
}

fn main() {
    let registry = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Manifest directory"))
        .join("../../registry");
    println!(
        "cargo:rerun-if-changed={}",
        registry.join("registry.toml").display()
    );
    let manifest: Manifest =
        toml::from_str(kinu_cli::REGISTRY).expect("Validated component registry metadata");
    let environment = kinu_cli::SourceEnvironment::new("nova", "neutral", "theme", "ui")
        .expect("Gallery Flow source environment");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Build output"));
    let ui = output.join("ui");
    let mut modules = BTreeMap::<PathBuf, String>::new();
    let mut assets = BTreeSet::new();
    let mut sources = String::new();
    for item in &manifest.items {
        if !item.name.starts_with("component-") && !item.name.starts_with("utility-") && item.name != "icon" {
            continue;
        }
        for file in &item.files {
            println!(
                "cargo:rerun-if-changed={}",
                registry.join(&file.source).display()
            );
        }
        let public = public_name(&item.name);
        let (name, rendered) = match &public {
            Some(name) => (name.as_str(), kinu_cli::component_sources(name, &environment)),
            None => (item.name.as_str(), kinu_cli::component_sources(&item.name, &environment)),
        };
        let rendered = rendered.unwrap_or_else(|error| panic!("Emit registry item {}: {error:#}", item.name));
        let files = item
            .files
            .iter()
            .filter(|file| file.kind == "rust")
            .collect::<Vec<_>>();
        assert_eq!(
            files.len(),
            rendered.len(),
            "Registry Rust source count for {}",
            item.name
        );
        for (file, source) in files.into_iter().zip(rendered) {
            assert_eq!(file.target, "ui", "Flow crate only emits UI sources");
            let destination = match &public {
                Some(_) if item.name.starts_with("utility-") => file.destination.clone(),
                Some(name) => PathBuf::from(format!("{}.rs", name.replace('-', "_"))),
                None => file.destination.clone(),
            };
            assert!(
                modules
                    .insert(destination.clone(), item.name.clone())
                    .is_none(),
                "Duplicate emitted module {}",
                destination.display()
            );
            write_source(&ui, &destination, &source);
            sources.push_str(&format!(
                "({:?}, {:?}, {:?}, include_str!(concat!(env!(\"OUT_DIR\"), {:?}))),\n",
                name, public.as_deref(), destination.to_str().expect("UTF-8 destination"),
                format!("/ui/{}", destination.display()),
            ));
        }
        for file in item.files.iter().filter(|file| file.kind == "asset") {
            assert_eq!(file.target, "ui", "Flow asset must target the UI directory");
            for path in [&file.source, &file.destination] {
                assert!(
                    path.components()
                        .all(|component| matches!(component, Component::Normal(_))),
                    "Registry asset path must be relative without traversal: {}",
                    path.display()
                );
            }
            assert!(
                assets.insert(file.destination.clone()),
                "Duplicate asset destination"
            );
            let destination = ui.join(&file.destination);
            fs::create_dir_all(destination.parent().expect("Asset parent"))
                .expect("Create asset directory");
            fs::copy(registry.join(&file.source), &destination).unwrap_or_else(|error| {
                panic!("Copy declared asset {}: {error}", file.source.display())
            });
        }
    }
    let mut root = String::new();
    let mut helpers = String::new();
    for destination in modules.keys() {
        let module = destination
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("Module identifier");
        let declaration = format!(
            "pub mod {module} {{ include!(concat!(env!(\"OUT_DIR\"), {:?})); }}\n",
            format!("/ui/{}", destination.display()),
        );
        match destination.parent() {
            Some(parent) if parent == Path::new("utils") => helpers.push_str(&declaration),
            Some(parent) if parent.as_os_str().is_empty() => root.push_str(&declaration),
            _ => panic!(
                "Unexpected component module destination {}",
                destination.display()
            ),
        }
    }
    root.push_str(&format!("pub mod utils {{\n{helpers}}}\n"));
    write_source(&ui, Path::new("mod.rs"), &root);
    fs::write(output.join("sources.rs"), format!("&[\n{sources}]\n"))
        .expect("Write CLI source inventory");
}
