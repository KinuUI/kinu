use quote::ToTokens;
use std::{env, fs, path::PathBuf};

fn main() {
    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Gallery manifest directory"))
            .join("../../registry");
    println!("cargo:rerun-if-changed={}", root.display());
    for component in ["button", "input"] {
        generate_component(&root, component);
    }
}

fn generate_component(root: &std::path::Path, component: &str) {
    let template = fs::read_to_string(root.join(format!("{component}.rs")))
        .expect("Component registry source");
    let presets: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.join("generated/presets.json")).expect("Preset metadata"),
    )
    .expect("Valid preset metadata");
    let mut functions = Vec::new();
    let mut arms = Vec::new();
    let names = [
        "nova", "vega", "maia", "lyra", "mira", "luma", "sera", "rhea",
    ];
    for (index, name) in names.iter().enumerate() {
        assert!(
            presets["styles"].get(name).is_some(),
            "Missing style {name}"
        );
        let environment = kinu_cli::SourceEnvironment::new(name, "neutral", "theme", "ui")
            .expect("Style environment");
        let sources = kinu_cli::component_sources(component, &environment)
            .expect("Generated component source");
        assert_eq!(sources.len(), 1);
        let parsed = syn::parse_file(&sources[0]).expect("Valid generated component");
        let mut function = parsed
            .items
            .into_iter()
            .find_map(|item| match item {
                syn::Item::Fn(function) if function.sig.ident == "presentation" => Some(function),
                _ => None,
            })
            .expect("Component presentation function");
        let arguments = function
            .sig
            .inputs
            .iter()
            .map(|argument| match argument {
                syn::FnArg::Typed(argument) => argument.pat.to_token_stream().to_string(),
                syn::FnArg::Receiver(_) => panic!("Presentation must be a free function"),
            })
            .collect::<Vec<_>>()
            .join(", ");
        function.sig.ident = syn::Ident::new(name, proc_macro2::Span::call_site());
        function.vis = syn::parse_quote!(pub(super));
        functions.push(function.into_token_stream().to_string());
        arms.push(format!("{index} => presets::{name}({arguments}),"));
    }
    let mut parsed = syn::parse_file(&template).expect("Button template");
    for item in &mut parsed.items {
        if let syn::Item::Fn(function) = item {
            if function.sig.ident == "presentation" {
                function.block = syn::parse_str(&format!("{{ match cx.try_global::<crate::component_catalog::SelectedStyle>().map_or(0, |style| style.0) {{ {} index => panic!(\"Unknown gallery component style {{index}}\"), }} }}", arms.join("\n"))).expect("Gallery style dispatch");
            }
        }
    }
    let output = format!(
        "{}\nmod presets {{ use super::*; {} }}\n",
        parsed.into_token_stream(),
        functions.join("\n")
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Build output"));
    fs::write(out.join(format!("styled_{component}.rs")), output)
        .expect("Write gallery-only style adapter");
}
