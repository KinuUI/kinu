use kinu_cli::{Config, InitOptions};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

fn consumer_cargo() -> Command {
    let mut command = Command::new("cargo");
    command
        .env(
            "CARGO_TARGET_DIR",
            std::env::var_os("CARGO_TARGET_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| sdk().join("target")),
        )
        .env("CARGO_INCREMENTAL", "0")
        .env("CARGO_PROFILE_DEV_DEBUG", "0");
    command
}
fn sdk() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn project() -> TempDir {
    let project = tempfile::tempdir().unwrap();
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(project.path().join("Cargo.toml"), "# Keep manifest comments.\n[package]\nname = \"kinu-installed-button-test\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[workspace]\n").unwrap();
    fs::write(
        project.path().join("src/lib.rs"),
        "// Existing application code.\npub fn existing() {}\n",
    )
    .unwrap();
    project
}
fn options(project: &Path) -> InitOptions {
    InitOptions {
        project: project.into(),
        sdk: kinu_cli::SdkSource::local(&project.canonicalize().unwrap(), &sdk()).unwrap(),
        style: kinu_cli::Style::Nova,
        base_color: kinu_cli::BaseColor::Neutral,
        root: None,
        ui: "src/ui".into(),
        theme: "src/theme.rs".into(),
    }
}
fn read(project: &Path, path: &str) -> String {
    fs::read_to_string(project.join(path)).unwrap()
}

#[test]
fn init_and_add_are_idempotent_and_preserve_the_customized_theme() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    assert!(read(p.path(), "Cargo.toml").starts_with("# Keep manifest comments."));
    assert_eq!(
        read(p.path(), "src/lib.rs").matches("pub mod ui;").count(),
        1
    );
    assert_eq!(read(p.path(), "src/ui/mod.rs"), "pub mod button;\n");
    assert!(
        !p.path().join("src/ui/icon.rs").exists(),
        "Adding Button alone must not install icons"
    );
    let theme = read(p.path(), "src/theme.rs") + "\n// Application customization.\n";
    fs::write(p.path().join("src/theme.rs"), &theme).unwrap();
    assert!(kinu_cli::init(options(p.path())).unwrap().is_empty());
    assert!(kinu_cli::add(p.path(), "button").unwrap().is_empty());
    assert_eq!(read(p.path(), "src/theme.rs"), theme);
    assert!(kinu_cli::diff(p.path(), "button").unwrap().is_empty());
}
#[test]
fn custom_paths_rewrite_theme_imports_and_wire_nested_modules() {
    let p = project();
    let mut setup = options(p.path());
    setup.theme = "src/styles/palette.rs".into();
    setup.ui = "src/widgets/controls".into();
    kinu_cli::init(setup).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    assert!(read(p.path(), "src/lib.rs").contains("pub mod styles;\n"));
    assert_eq!(read(p.path(), "src/styles/mod.rs"), "pub mod palette;\n");
    assert_eq!(read(p.path(), "src/widgets/mod.rs"), "pub mod controls;\n");
    assert_eq!(
        read(p.path(), "src/widgets/controls/mod.rs"),
        "pub mod button;\n"
    );
    assert!(
        read(p.path(), "src/widgets/controls/button.rs")
            .contains("use crate::styles::palette::Theme;")
    );
}
#[test]
fn changed_component_is_reported_and_never_overwritten() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    let path = p.path().join("src/ui/button.rs");
    let local = read(p.path(), "src/ui/button.rs") + "\n// Local button behavior.\n";
    fs::write(&path, &local).unwrap();
    let error = kinu_cli::add(p.path(), "button").unwrap_err().to_string();
    assert!(error.contains("local changes"));
    assert_eq!(fs::read_to_string(&path).unwrap(), local);
    let diff = kinu_cli::diff(p.path(), "button").unwrap();
    assert!(diff.contains("--- installed/src/ui/button.rs"));
    assert!(diff.contains("-// Local button behavior."));
}
#[test]
fn invalid_paths_inline_modules_and_foreign_gpui_fail_before_writing() {
    let p = project();
    let original = read(p.path(), "Cargo.toml");
    let mut setup = options(p.path());
    setup.theme = "../theme.rs".into();
    assert!(kinu_cli::init(setup).is_err());
    assert_eq!(read(p.path(), "Cargo.toml"), original);
    assert!(!p.path().join("kinu.toml").exists());
    fs::write(p.path().join("src/lib.rs"), "mod ui {}\n").unwrap();
    kinu_cli::init(options(p.path())).unwrap();
    let root = read(p.path(), "src/lib.rs");
    assert!(
        kinu_cli::add(p.path(), "button")
            .unwrap_err()
            .to_string()
            .contains("inline")
    );
    assert_eq!(read(p.path(), "src/lib.rs"), root);
    assert!(!p.path().join("src/ui/button.rs").exists());
    let other = project();
    fs::write(
        other.path().join("Cargo.toml"),
        original + "\n[dependencies]\ngpui = \"0.2\"\n",
    )
    .unwrap();
    assert!(
        kinu_cli::init(options(other.path()))
            .unwrap_err()
            .to_string()
            .contains("not the selected Kinu source")
    );
    assert!(!other.path().join("kinu.toml").exists());
}
#[test]
fn existing_flat_parent_module_and_unknown_registry_item_are_handled_explicitly() {
    let p = project();
    fs::write(p.path().join("src/lib.rs"), "pub mod ui;\n").unwrap();
    fs::write(p.path().join("src/ui.rs"), "// Existing UI module.\n").unwrap();
    kinu_cli::init(options(p.path())).unwrap();
    assert!(
        kinu_cli::add(p.path(), "missing")
            .unwrap_err()
            .to_string()
            .contains("Unknown registry item")
    );
    assert_eq!(read(p.path(), "src/ui.rs"), "// Existing UI module.\n");
    kinu_cli::add(p.path(), "button").unwrap();
    assert_eq!(
        read(p.path(), "src/ui.rs"),
        "// Existing UI module.\npub mod button;\n"
    );
    assert!(!p.path().join("src/ui/mod.rs").exists());
}
#[test]
fn cargo_subcommand_installs_both_paths_and_builds_a_native_application() {
    for custom in [false, true] {
        let p = project();
        let executable = env!("CARGO_BIN_EXE_cargo-kinu");
        let mut init = Command::new(executable);
        init.arg("kinu")
            .arg("init")
            .arg("--project")
            .arg(p.path())
            .arg("--kinu-path")
            .arg(sdk());
        if custom {
            init.args([
                "--ui",
                "src/design/controls",
                "--theme",
                "src/design/palette.rs",
            ]);
        }
        let output = init.output().unwrap();
        assert!(
            output.status.success(),
            "init: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let output = Command::new(executable)
            .args(["kinu", "add", "button", "--project"])
            .arg(p.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "add: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let config: Config = toml::from_str(&read(p.path(), "kinu.toml")).unwrap();
        let usage = if custom {
            "pub fn button() -> impl gpui::IntoElement { use gpui::prelude::*; design::controls::button::Button::new(\"example\").child(\"Save\") }\n"
        } else {
            "pub fn button() -> impl gpui::IntoElement { use gpui::prelude::*; ui::button::Button::new(\"example\").child(\"Save\") }\n"
        };
        let root = p.path().join(config.root);
        fs::write(&root, fs::read_to_string(&root).unwrap() + usage).unwrap();
        let theme_module = if custom { "design::palette" } else { "theme" };
        let app_source = format!(
            r#"
use gpui::{{App, Context, IntoElement, Render, Window, WindowOptions, prelude::*}};
use kinu_installed_button_test as application;
struct Consumer;
impl Render for Consumer {{
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {{
        gpui::div().size_full().flex().items_center().justify_center().child(application::button())
    }}
}}
fn main() {{ gpui_platform::application().run(|cx: &mut App| {{
    application::{theme_module}::install(cx).expect("Installed theme and fonts must load");
    cx.open_window(WindowOptions::default(), |_,cx| cx.new(|_| Consumer)).expect("Installed native application must open");
    cx.activate(true);
}}); }}
"#
        );
        fs::write(p.path().join("src/main.rs"), app_source).unwrap();
        let output = consumer_cargo()
            .args(["build", "--offline", "--manifest-path"])
            .arg(p.path().join("Cargo.toml"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "generated consumer (custom={custom}):\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn selected_presets_embed_literals_and_portable_sdk_paths() {
    for style in [
        kinu_cli::Style::Nova,
        kinu_cli::Style::Vega,
        kinu_cli::Style::Maia,
        kinu_cli::Style::Lyra,
        kinu_cli::Style::Mira,
        kinu_cli::Style::Luma,
        kinu_cli::Style::Sera,
        kinu_cli::Style::Rhea,
    ] {
        for color in [
            kinu_cli::BaseColor::Neutral,
            kinu_cli::BaseColor::Stone,
            kinu_cli::BaseColor::Zinc,
            kinu_cli::BaseColor::Mauve,
            kinu_cli::BaseColor::Olive,
            kinu_cli::BaseColor::Mist,
            kinu_cli::BaseColor::Taupe,
        ] {
            let p = project();
            let mut setup = options(p.path());
            setup.style = style;
            setup.base_color = color;
            kinu_cli::init(setup).unwrap();
            kinu_cli::add(p.path(), "button_group").unwrap();
            kinu_cli::add(p.path(), "spinner").unwrap();
            let button = read(p.path(), "src/ui/button.rs");
            let theme = read(p.path(), "src/theme.rs");
            let theme_data = read(p.path(), "src/theme.toml");
            assert!(!button.contains("include!"));
            assert!(!theme.contains("generated/"));
            assert!(
                theme_data.contains(
                    style
                        .font()
                        .replace("JetBrainsMono", "JetBrains Mono")
                        .replace("NotoSans", "Noto Sans")
                        .as_str()
                )
            );
            let expected = fs::read(sdk().join(format!(
                "registry/assets/fonts/{}/static/{}-500.ttf",
                style.font_folder(),
                style.font()
            )))
            .unwrap();
            assert_eq!(
                fs::read(p.path().join("src/fonts/Sans-500.ttf")).unwrap(),
                expected
            );
            let manifest = read(p.path(), "Cargo.toml");
            let configuration = read(p.path(), "kinu.toml");
            assert!(manifest.contains("gpui_platform"));
            let manifest: toml::Value = toml::from_str(&manifest).unwrap();
            for name in ["gpui", "kinu_ui", "gpui_platform"] {
                assert!(
                    !Path::new(manifest["dependencies"][name]["path"].as_str().unwrap())
                        .is_absolute()
                );
            }
            let config: Config = toml::from_str(&configuration).unwrap();
            let kinu_cli::SdkSource::Local { path } = config.sdk else {
                panic!("Expected local SDK");
            };
            assert!(!path.is_absolute());
            assert!(kinu_cli::diff(p.path(), "button_group").unwrap().is_empty());
            assert!(kinu_cli::diff(p.path(), "spinner").unwrap().is_empty());
            for path in [
                "src/ui/button.rs",
                "src/ui/button_group.rs",
                "src/ui/spinner.rs",
                "src/ui/icon.rs",
                "src/theme.rs",
            ] {
                syn::parse_file(&read(p.path(), path)).unwrap();
            }
        }
    }
}
#[test]
fn installed_cli_requires_an_explicit_sdk_outside_the_checkout() {
    let p = project();
    let executable = p.path().join("cargo-kinu");
    fs::copy(env!("CARGO_BIN_EXE_cargo-kinu"), &executable).unwrap();
    let output = Command::new(&executable)
        .arg("init")
        .current_dir(p.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Select the Kinu SDK explicitly"));
    assert!(!p.path().join("kinu.toml").exists());
}

#[test]
fn icon_asset_inventory_matches_the_declared_registry_and_hashes() {
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use std::collections::BTreeSet;
    #[derive(Deserialize)]
    struct Asset {
        file: String,
        sha256: String,
    }
    #[derive(Deserialize)]
    struct Manifest {
        files: Vec<Asset>,
    }
    let root = sdk().join("registry");
    let icons = root.join("assets/icons");
    let manifest: Manifest =
        serde_json::from_str(&fs::read_to_string(icons.join("manifest.json")).unwrap()).unwrap();
    let recorded = manifest
        .files
        .iter()
        .map(|f| f.file.clone())
        .collect::<BTreeSet<_>>();
    let actual = fs::read_dir(&icons)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != "manifest.json")
        .collect::<BTreeSet<_>>();
    assert_eq!(
        recorded, actual,
        "Icon manifest must contain exactly the existing deployable assets"
    );
    let registry = fs::read_to_string(root.join("registry.toml")).unwrap();
    for asset in manifest.files {
        assert!(
            registry.contains(&format!("\"assets/icons/{}\"", asset.file)),
            "Undeclared icon asset: {}",
            asset.file
        );
        let bytes = fs::read(icons.join(&asset.file)).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(bytes)),
            asset.sha256,
            "Icon asset hash: {}",
            asset.file
        );
    }
}

#[test]
fn edited_theme_toml_is_preserved_and_missing_requirements_fail_before_writes() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let original = read(p.path(), "src/theme.toml");
    let edited = original.replace("oklch(0.205 0 0)", "#123456") + "\n# App customization\n";
    fs::write(p.path().join("src/theme.toml"), &edited).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    assert_eq!(read(p.path(), "src/theme.toml"), edited);
    let diff = kinu_cli::diff(p.path(), "theme").unwrap();
    assert!(
        diff.contains("installed/src/theme.toml") && diff.contains("#123456"),
        "{diff}"
    );
    let missing = edited
        .lines()
        .filter(|line| !line.starts_with("primary ="))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(p.path().join("src/theme.toml"), &missing).unwrap();
    let root = read(p.path(), "src/lib.rs");
    let error = kinu_cli::add(p.path(), "button_group")
        .unwrap_err()
        .to_string();
    for expected in ["theme.toml", "table=light", "table=dark", "primary"] {
        assert!(error.contains(expected), "{error}");
    }
    assert_eq!(read(p.path(), "src/theme.toml"), missing);
    assert_eq!(read(p.path(), "src/lib.rs"), root);
    assert!(!p.path().join("src/ui/button_group.rs").exists());
}
#[test]
fn source_owned_custom_token_works_after_cli_add_in_an_independent_crate() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let theme_data = read(p.path(), "src/theme.toml")
        .replace("[light]", "[light]\nsuccess = \"#008844\"")
        .replace("[dark]", "[dark]\nsuccess = \"#44dd88\"");
    fs::write(p.path().join("src/theme.toml"), &theme_data).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    assert_eq!(read(p.path(), "src/theme.toml"), theme_data);
    let original_root = read(p.path(), "src/lib.rs");
    let rejected_test = "\n#[test] fn unknown_token_requires_a_typed_field() { let error=theme::load(include_str!(\"theme.toml\"),\"src/theme.toml\").unwrap_err().to_string(); assert!(error.contains(\"success\") && error.contains(\"theme.rs\"), \"{error}\"); }\n";
    fs::write(
        p.path().join("src/lib.rs"),
        original_root.clone() + rejected_test,
    )
    .unwrap();
    let output = consumer_cargo()
        .args(["test", "--offline", "--lib", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Undeclared-token consumer: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let theme = read(p.path(), "src/theme.rs").replacen(
        "pub struct Theme {",
        "pub struct Theme {\n    pub success: ThemeColor,",
        1,
    );
    fs::write(p.path().join("src/theme.rs"), &theme).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    assert_eq!(read(p.path(), "src/theme.rs"), theme);
    let accepted_test = "\n#[test] fn typed_custom_token_loads() { let palette=theme::load(include_str!(\"theme.toml\"),\"src/theme.toml\").unwrap(); let light=gpui::Rgba::from(palette.light.success); let expected=gpui::rgb(0x008844); for (actual,expected) in [(light.r,expected.r),(light.g,expected.g),(light.b,expected.b)] { assert!((actual-expected).abs()<0.00001); } let dark=gpui::Rgba::from(palette.dark.success); assert!((dark.g-gpui::rgb(0x44dd88).g).abs()<0.00001); }\n";
    fs::write(p.path().join("src/lib.rs"), original_root + accepted_test).unwrap();
    let output = consumer_cargo()
        .args(["test", "--offline", "--lib", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Custom-token consumer: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn separator_installs_editable_source_with_custom_theme_path_and_builds() {
    let project = project();
    let mut setup = options(project.path());
    setup.theme = "src/styles/palette.rs".into();
    setup.ui = "src/widgets/controls".into();
    kinu_cli::init(setup).unwrap();
    kinu_cli::add(project.path(), "separator").unwrap();
    let source = read(project.path(), "src/widgets/controls/separator.rs");
    assert!(source.contains("use crate::styles::palette::Theme;"));
    assert_eq!(
        read(project.path(), "src/widgets/controls/mod.rs"),
        "pub mod separator;\n"
    );
    assert!(
        kinu_cli::add(project.path(), "separator")
            .unwrap()
            .is_empty()
    );
    let layout = r#"
pub fn layout() -> impl gpui::IntoElement {
    use gpui::prelude::*;
    gpui::div().h(gpui::px(20.)).child(
        widgets::controls::separator::Separator::new("divider")
            .orientation(gpui::Orientation::Vertical)
            .kind(kinu_ui::SeparatorKind::Decorative)
            .bg(gpui::rgb(0x123456)),
    )
}
"#;
    let original = read(project.path(), "src/lib.rs");
    fs::write(project.path().join("src/lib.rs"), original + layout).unwrap();
    let output = consumer_cargo()
        .args(["build", "--offline", "--manifest-path"])
        .arg(project.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Installed Separator: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let edited = source + "\n// Application-owned separator.\n";
    fs::write(
        project.path().join("src/widgets/controls/separator.rs"),
        &edited,
    )
    .unwrap();
    let error = kinu_cli::add(project.path(), "separator")
        .unwrap_err()
        .to_string();
    assert!(error.contains("local changes"), "{error}");
    assert_eq!(
        read(project.path(), "src/widgets/controls/separator.rs"),
        edited
    );
}

#[test]
fn cli_routes_application_commands_to_a_shared_ui_crate() {
    let workspace = tempfile::tempdir().unwrap();
    fs::write(
        workspace.path().join("Cargo.toml"),
        "[workspace]\nmembers=['apps/desktop']\nresolver='2'\n",
    )
    .unwrap();
    let app = workspace.path().join("apps/desktop");
    fs::create_dir_all(app.join("src")).unwrap();
    fs::write(
        app.join("Cargo.toml"),
        "[package]\nname='desktop'\nversion='0.1.0'\nedition='2024'\n",
    )
    .unwrap();
    fs::write(app.join("src/main.rs"), "fn main() {}\n").unwrap();
    let executable = env!("CARGO_BIN_EXE_cargo-kinu");
    for arguments in [
        vec!["init", "--shared-ui", "crates/ui", "--sdk-version", "0.1.1"],
        vec!["add", "button"],
        vec!["diff", "button"],
    ] {
        let output = Command::new(executable)
            .arg("kinu")
            .args(arguments)
            .arg("--project")
            .arg(&app)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let shared = workspace.path().join("crates/ui");
    assert!(shared.join("src/ui/button.rs").is_file());
    assert!(!app.join("src/ui").exists());
    let sdk = Config::read(&shared).unwrap().sdk;
    assert_eq!(
        sdk,
        kinu_cli::SdkSource::Registry {
            version: "0.1.1".into()
        }
    );
    assert!(!read(&app, "Cargo.toml").contains("serde"));
    assert!(!read(&app, "Cargo.toml").contains("toml ="));
}

#[test]
fn every_button_preset_compiles_without_gallery_and_new_sizes_require_a_match_arm() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let directory = p.path().join("src/presets");
    fs::create_dir(&directory).unwrap();
    let names = [
        "nova", "vega", "maia", "lyra", "mira", "luma", "sera", "rhea",
    ];
    let mut modules = String::from("pub mod theme;\npub mod presets {\n");
    for name in names {
        let environment = kinu_cli::SourceEnvironment::new(name, "neutral", "theme", "ui").unwrap();
        let sources = kinu_cli::component_sources("button", &environment).unwrap();
        assert_eq!(sources.len(), 1);
        for removed in [
            "ButtonStyle",
            "ButtonMetrics",
            "SelectedButtonStyle",
            "fn index(",
            "1000000",
            "metrics[",
        ] {
            assert!(!sources[0].contains(removed), "{name}: {removed}");
        }
        fs::write(directory.join(format!("{name}.rs")), &sources[0]).unwrap();
        modules.push_str(&format!("pub mod {name};\n"));
        let input = kinu_cli::component_sources("input", &environment).unwrap();
        assert_eq!(input.len(), 1);
        assert!(!input[0].contains("InputStyle"));
        fs::write(directory.join(format!("{name}_input.rs")), &input[0]).unwrap();
        modules.push_str(&format!("pub mod {name}_input;\n"));
    }
    modules.push_str("}\n");
    fs::write(p.path().join("src/lib.rs"), modules).unwrap();
    let output = consumer_cargo()
        .args(["check", "--offline", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let nova = directory.join("nova.rs");
    let original = fs::read_to_string(&nova).unwrap();
    fs::write(
        &nova,
        original.replace(
            "pub enum ButtonSize {",
            "pub enum ButtonSize {\n    Custom,",
        ),
    )
    .unwrap();
    let output = consumer_cargo()
        .args(["check", "--offline", "--locked", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        !output.status.success(),
        "An unhandled size must not compile"
    );
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostic.contains("non-exhaustive") && diagnostic.contains("Custom"),
        "{diagnostic}"
    );
}

#[test]
fn generated_button_applies_variant_before_size_without_redundant_icon_padding() {
    use quote::ToTokens;
    for name in [
        "nova", "vega", "maia", "lyra", "mira", "luma", "sera", "rhea",
    ] {
        let environment = kinu_cli::SourceEnvironment::new(name, "neutral", "theme", "ui").unwrap();
        let sources = kinu_cli::component_sources("button", &environment).unwrap();
        let parsed = syn::parse_file(&sources[0]).unwrap();
        let function = parsed
            .items
            .into_iter()
            .find_map(|item| match item {
                syn::Item::Fn(function) if function.sig.ident == "presentation" => Some(function),
                _ => None,
            })
            .unwrap();
        let variant = function
            .block
            .stmts
            .iter()
            .position(|statement| match statement {
                syn::Stmt::Expr(syn::Expr::Match(expression), _) => {
                    expression.expr.to_token_stream().to_string() == "variant"
                }
                _ => false,
            })
            .expect("Explicit variant match");
        let size = function
            .block
            .stmts
            .iter()
            .position(|statement| match statement {
                syn::Stmt::Local(local) => {
                    local.init.as_ref().is_some_and(|init| match &*init.expr {
                        syn::Expr::Match(expression) => {
                            expression.expr.to_token_stream().to_string() == "size"
                        }
                        _ => false,
                    })
                }
                _ => false,
            })
            .expect("Explicit size match");
        assert!(
            variant < size,
            "{name}: size customizations must override variant defaults"
        );
        for redundant in [
            ".pl(px(0.0))",
            ".pr(px(0.0))",
            "theme.radius * 1.0",
            "group_radius",
        ] {
            assert!(!sources[0].contains(redundant), "{name}: {redundant}");
        }
    }
}

#[test]
fn copied_input_has_no_global_style_registry_or_gallery_dependency() {
    for name in [
        "nova", "vega", "maia", "lyra", "mira", "luma", "sera", "rhea",
    ] {
        let environment = kinu_cli::SourceEnvironment::new(name, "neutral", "theme", "ui").unwrap();
        let sources = kinu_cli::component_sources("input", &environment).unwrap();
        assert_eq!(sources.len(), 1);
        for removed in [
            "InputStyle",
            "InputChrome",
            "InputBorder",
            "default_style",
            "component_catalog",
            "try_global",
            "set_global",
        ] {
            assert!(!sources[0].contains(removed), "{name}: {removed}");
        }
        assert!(sources[0].contains("fn presentation("));
    }
}
