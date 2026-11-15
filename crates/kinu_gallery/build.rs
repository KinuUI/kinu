use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Gallery manifest directory"))
        .join("../../registry");
    println!("cargo:rerun-if-changed={}", root.display());
    let environment = kinu_cli::SourceEnvironment::new("nova", "neutral", "theme", "components")
        .expect("Documentation component environment");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Build output"));
    for component in ["button", "select"] {
        let mut sources = kinu_cli::component_sources(component, &environment)
            .expect("Generate documentation control");
        assert_eq!(sources.len(), 1, "One complete source for {component}");
        fs::write(out.join(format!("page_{component}.rs")), sources.remove(0))
            .expect("Write documentation component source");
    }
}
