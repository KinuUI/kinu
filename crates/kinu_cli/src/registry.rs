use anyhow::{Context, Result, ensure};
#[cfg(test)]
use include_dir::Dir;
use quote::ToTokens;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
};
use syn::spanned::Spanned;

include!(concat!(env!("OUT_DIR"), "/registry_bundle.rs"));
pub const MANIFEST: &str = include_str!("../../../registry/registry.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub version: u32,
    pub items: Vec<Item>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub registry_dependencies: Vec<String>,
    pub required_theme_tokens: Vec<String>,
    pub files: Vec<RegistryFile>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Theme,
    Ui,
    ThemeAsset,
    ThemeData,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryFile {
    pub source: PathBuf,
    pub target: Target,
    pub destination: PathBuf,
    pub imports: Vec<Import>,
    pub bindings: Vec<Binding>,
    pub kind: FileKind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Rust,
    Toml,
    Asset,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Binding {
    RustFunction { function: String, source: String },
    TomlTable { table: String, source: String },
    TomlValue { key: String, source: String },
}
impl Binding {
    pub fn source(&self) -> &str {
        match self {
            Self::RustFunction { source, .. }
            | Self::TomlTable { source, .. }
            | Self::TomlValue { source, .. } => source,
        }
    }
}
/// Applies a declared AST transformation while retaining unrelated TOML comments and ordering.
pub fn apply_binding(content: &str, binding: &Binding, replacement: &str) -> Result<String> {
    if let Binding::RustFunction { function, .. } = binding {
        return rewrite_function(content, function, replacement);
    }
    let replacement: toml_edit::DocumentMut =
        replacement.parse().context("Parse TOML binding source")?;
    let mut document: toml_edit::DocumentMut = content.parse().context("Parse TOML template")?;
    match binding {
        Binding::TomlTable { table, .. } => {
            let target = document
                .get_mut(table)
                .and_then(toml_edit::Item::as_table_mut)
                .with_context(|| format!("Missing TOML template table {table}"))?;
            ensure!(
                target.len() == replacement.as_table().len()
                    && target.iter().all(|(key, _)| replacement.get(key).is_some()),
                "TOML binding table {table} has a different set of keys"
            );
            for (key, value) in replacement.as_table() {
                let original = target.get(key).expect("Validated TOML binding key");
                target[key] = decorated_toml_value(original, value)?;
            }
        }
        Binding::TomlValue { key, .. } => {
            let original = document
                .get(key)
                .with_context(|| format!("Missing TOML template key {key}"))?;
            let value = replacement
                .get(key)
                .with_context(|| format!("Missing TOML binding key {key}"))?;
            document[key] = decorated_toml_value(original, value)?;
        }
        Binding::RustFunction { .. } => unreachable!("Rust binding returned above"),
    }
    Ok(document.to_string())
}
fn decorated_toml_value(
    original: &toml_edit::Item,
    replacement: &toml_edit::Item,
) -> Result<toml_edit::Item> {
    let original = original
        .as_value()
        .context("TOML binding target must be a value")?;
    let mut replacement = replacement
        .as_value()
        .context("TOML binding source must be a value")?
        .clone();
    *replacement.decor_mut() = original.decor().clone();
    Ok(toml_edit::Item::Value(replacement))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    pub statement: String,
    pub target: Target,
}

pub fn relative(path: &Path) -> Result<()> {
    ensure!(
        !path.as_os_str().is_empty()
            && path.components().all(|c| matches!(c, Component::Normal(_))),
        "Expected a relative path without traversal, got {}",
        path.display()
    );
    Ok(())
}
impl Registry {
    pub fn bundled() -> Result<Self> {
        Self::validate(MANIFEST, |path| bundled_source(path).is_some())
    }
    #[cfg(test)]
    fn parse(text: &str, files: &Dir<'_>) -> Result<Self> {
        Self::validate(text, |path| files.get_file(path).is_some())
    }
    fn validate(text: &str, available: impl Fn(&Path) -> bool) -> Result<Self> {
        let registry: Self = toml::from_str(text).context("Parse registry.toml")?;
        ensure!(
            registry.version == 2,
            "Unsupported registry version {}",
            registry.version
        );
        let mut names = BTreeSet::new();
        let mut destinations = BTreeSet::new();
        for item in &registry.items {
            syn::parse_str::<syn::Ident>(&item.name)
                .with_context(|| format!("Invalid registry item {}", item.name))?;
            ensure!(
                names.insert(&item.name),
                "Duplicate registry item {}",
                item.name
            );
            ensure!(
                !item.files.is_empty(),
                "Registry item {} has no files",
                item.name
            );
            for file in &item.files {
                relative(&file.source)?;
                relative(&file.destination)?;
                ensure!(
                    file.source.to_string_lossy().contains("{font") || available(&file.source),
                    "Registry source is missing: {}",
                    file.source.display()
                );
                let key = (format!("{:?}", file.target), &file.destination);
                ensure!(
                    destinations.insert(key),
                    "Duplicate registry destination {}",
                    file.destination.display()
                );
                for import in &file.imports {
                    syn::parse_str::<syn::ItemUse>(&import.statement)?;
                }
            }
        }
        for item in &registry.items {
            registry.resolve(&item.name)?;
        }
        Ok(registry)
    }
    pub fn resolve(&self, name: &str) -> Result<Vec<&Item>> {
        Ok(Resolution::default().visit(self, name)?.ordered)
    }
    pub fn source(&self, path: &Path) -> Result<&'static [u8]> {
        bundled_source(path).with_context(|| format!("Missing registry source {}", path.display()))
    }
}
fn bundled_source(path: &Path) -> Option<&'static [u8]> {
    BUNDLED_FILES
        .iter()
        .find(|(name, _)| Path::new(name) == path)
        .map(|(_, bytes)| *bytes)
}

#[derive(Default)]
struct Resolution<'a> {
    active: BTreeSet<String>,
    done: BTreeSet<String>,
    ordered: Vec<&'a Item>,
}
impl<'a> Resolution<'a> {
    fn visit(mut self, registry: &'a Registry, name: &str) -> Result<Self> {
        if self.done.contains(name) {
            return Ok(self);
        }
        ensure!(
            self.active.insert(name.to_owned()),
            "Registry dependency cycle at {name}"
        );
        let item = registry
            .items
            .iter()
            .find(|i| i.name == name)
            .with_context(|| format!("Unknown registry item {name}"))?;
        for dependency in &item.registry_dependencies {
            self = self.visit(registry, dependency)?;
        }
        self.active.remove(name);
        self.done.insert(name.to_owned());
        self.ordered.push(item);
        Ok(self)
    }
}
fn byte_offset(source: &str, position: proc_macro2::LineColumn) -> Result<usize> {
    let start: usize = source
        .split_inclusive('\n')
        .take(
            position
                .line
                .checked_sub(1)
                .context("Invalid source span line")?,
        )
        .map(str::len)
        .sum();
    let offset = start + position.column;
    ensure!(
        source.is_char_boundary(offset),
        "Invalid source span at {}:{}",
        position.line,
        position.column
    );
    Ok(offset)
}
/// Rewrites exactly one parsed import; comments and matching text in strings are untouched.
pub fn rewrite_import(source: &str, statement: &str, module: &str) -> Result<String> {
    let expected: syn::ItemUse = syn::parse_str(statement)?;
    let expected_tokens = expected.to_token_stream().to_string();
    let parsed = syn::parse_file(source)?;
    let found: Vec<_> = parsed
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Use(import) if import.to_token_stream().to_string() == expected_tokens => {
                Some(import)
            }
            _ => None,
        })
        .collect();
    ensure!(
        found.len() == 1,
        "Expected exactly one registry import `{statement}`, found {}",
        found.len()
    );
    let syn::UseTree::Path(root) = &expected.tree else {
        anyhow::bail!("Registry import must start with crate::");
    };
    ensure!(
        root.ident == "crate",
        "Registry import must start with crate::"
    );
    let syn::UseTree::Path(old_module) = &*root.tree else {
        anyhow::bail!("Registry import must have a module prefix");
    };
    let tail = old_module.tree.to_token_stream();
    let replacement = format!("use crate::{module}::{tail};");
    syn::parse_str::<syn::ItemUse>(&replacement)?;
    let span = found[0].span();
    let start = byte_offset(source, span.start())?;
    let end = byte_offset(source, span.end())?;
    let updated = format!("{}{replacement}{}", &source[..start], &source[end..]);
    syn::parse_file(&updated)?;
    Ok(updated)
}

/// Replaces one explicitly declared template function body, preserving the rest of the file.
pub fn rewrite_function(source: &str, name: &str, expression: &str) -> Result<String> {
    let parsed_expression = syn::parse_str::<syn::Expr>(expression)
        .with_context(|| format!("Invalid registry expression for {name}"))?;
    let parsed = syn::parse_file(source)?;
    let found: Vec<_> = parsed
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == name => Some(function),
            _ => None,
        })
        .collect();
    ensure!(
        found.len() == 1,
        "Expected exactly one registry function {name}, found {}",
        found.len()
    );
    let span = found[0].block.span();
    let start = byte_offset(source, span.start())?;
    let end = byte_offset(source, span.end())?;
    let body = if matches!(parsed_expression, syn::Expr::Block(_)) {
        expression.to_owned()
    } else {
        format!("{{ {expression} }}")
    };
    let result = format!("{}{body}{}", &source[..start], &source[end..]);
    syn::parse_file(&result)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toml_bindings_preserve_template_comments_and_order() {
        let source = "# App theme\nfont-sans = \"Old\" # font comment\n\n# Light palette\n[light]\nprimary = \"#000\" # primary comment\nforeground = \"#fff\"\n";
        let binding = Binding::TomlTable {
            table: "light".into(),
            source: "unused".into(),
        };
        let result = apply_binding(
            source,
            &binding,
            "primary = \"#123\"\nforeground = \"#456\"\n",
        )
        .unwrap();
        for comment in [
            "# App theme",
            "# font comment",
            "# Light palette",
            "# primary comment",
        ] {
            assert!(result.contains(comment), "{result}");
        }
        assert!(result.find("primary =").unwrap() < result.find("foreground =").unwrap());
        let font = Binding::TomlValue {
            key: "font-sans".into(),
            source: "unused".into(),
        };
        let result = apply_binding(&result, &font, "font-sans = \"Geist\"\n").unwrap();
        assert!(result.contains("\"Geist\" # font comment"), "{result}");
    }

    #[test]
    fn imports_are_parsed_and_must_match_exactly_once() {
        let source = "// use crate::theme::Theme;\nuse crate :: theme :: Theme;\nconst TEXT: &str = \"use crate::theme::Theme;\";\n";
        let actual = rewrite_import(source, "use crate::theme::Theme;", "design::palette").unwrap();
        assert!(actual.contains("use crate::design::palette::Theme;"));
        assert!(actual.starts_with("// use crate::theme::Theme;"));
        assert!(actual.contains("const TEXT: &str = \"use crate::theme::Theme;\";"));
        assert!(rewrite_import("fn main() {}", "use crate::theme::Theme;", "theme").is_err());
        assert!(
            rewrite_import(
                "use crate::theme::Theme; use crate::theme::Theme;",
                "use crate::theme::Theme;",
                "theme"
            )
            .is_err()
        );
    }
    #[test]
    fn bundle_excludes_development_sources_and_removed_icons() {
        for (path, _) in BUNDLED_FILES {
            assert!(!path.starts_with("reference/"));
            assert!(!path.starts_with("fonts/"));
            assert!(!(path.starts_with("generated/colors/") && path.ends_with(".rs")));
            assert!(!path.ends_with("/font.rs"));
            assert!(
                ![
                    "catalog.rs",
                    "generate.py",
                    "generated/presets.json",
                    "assets/icons/arrow-left.svg"
                ]
                .contains(path)
            );
        }
        let registry = Registry::bundled().unwrap();
        let names: Vec<_> = registry
            .resolve("button")
            .unwrap()
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["theme", "button"],
            "A plain button must not depend on the icon component"
        );
        let names: Vec<_> = registry
            .resolve("input")
            .unwrap()
            .iter()
            .map(|item| item.name.as_str())
            .collect();
        assert_eq!(names, ["theme", "input"]);
    }

    #[test]
    fn arbitrary_registry_items_need_no_rust_source_enum() {
        static SOURCES: Dir<'static> = Dir::new(
            "",
            &[include_dir::DirEntry::File(include_dir::File::new(
                "custom.rs",
                b"pub struct Custom;",
            ))],
        );
        let text = "version = 2\n[[items]]\nname = 'custom'\nrequired_theme_tokens = []\nregistry_dependencies = []\n[[items.files]]\nsource = 'custom.rs'\ntarget = 'ui'\ndestination = 'custom.rs'\nimports = []\nbindings = []\nkind = 'rust'\n";
        let registry = Registry::parse(text, &SOURCES).unwrap();
        assert_eq!(
            registry.resolve("custom").unwrap()[0].files[0].source,
            Path::new("custom.rs")
        );
        assert!(Registry::parse(&text.replace("custom.rs", "missing.rs"), &SOURCES).is_err());
        assert!(
            Registry::parse(
                &text.replace(
                    "registry_dependencies = []",
                    "registry_dependencies = ['custom']"
                ),
                &SOURCES
            )
            .is_err()
        );
        assert!(
            Registry::parse(
                &text.replace("destination = 'custom.rs'", "destination = '../escape.rs'"),
                &SOURCES
            )
            .is_err()
        );
    }
    fn token_config() -> crate::Config {
        crate::Config {
            version: 2,
            sdk: crate::SdkSource::Local { path: "sdk".into() },
            root: "src/lib.rs".into(),
            ui: "src/ui".into(),
            theme: "src/theme.rs".into(),
            style: crate::Style::Nova,
            base_color: crate::BaseColor::Neutral,
        }
    }
    fn token_registry(destinations: &[&str]) -> Registry {
        static SOURCES: Dir<'static> = Dir::new(
            "",
            &[
                include_dir::DirEntry::File(include_dir::File::new(
                    "theme.rs",
                    b"pub struct Theme;",
                )),
                include_dir::DirEntry::File(include_dir::File::new("palette.toml", b"")),
            ],
        );
        let mut text = "version = 2\n[[items]]\nname = 'theme'\nrequired_theme_tokens = []\nregistry_dependencies = []\n[[items.files]]\nsource = 'theme.rs'\ntarget = 'theme'\ndestination = 'theme.rs'\nimports = []\nbindings = []\nkind = 'rust'\n".to_owned();
        for destination in destinations {
            text.push_str(&format!("[[items.files]]\nsource = 'palette.toml'\ntarget = 'theme_data'\ndestination = '{destination}'\nimports = []\nbindings = []\nkind = 'toml'\n"));
        }
        text.push_str("[[items]]\nname = 'button'\nrequired_theme_tokens = ['primary']\nregistry_dependencies = ['theme']\n[[items.files]]\nsource = 'theme.rs'\ntarget = 'ui'\ndestination = 'button.rs'\nimports = []\nbindings = []\nkind = 'rust'\n");
        Registry::parse(&text, &SOURCES).unwrap()
    }
    fn check_tokens(project: &Path, config: &crate::Config, registry: &Registry) -> Result<()> {
        crate::validate_required_theme_tokens(
            project,
            config,
            registry,
            &registry.resolve("button")?,
        )
    }
    #[test]
    fn bundled_theme_token_validation_preserves_files_on_failure() {
        let project = tempfile::tempdir().unwrap();
        std::fs::create_dir(project.path().join("src")).unwrap();
        let path = project.path().join("src/theme.toml");
        let source = include_str!("../../../registry/theme.toml");
        std::fs::write(&path, source).unwrap();
        let registry = Registry::bundled().unwrap();
        check_tokens(project.path(), &token_config(), &registry).unwrap();
        let missing = source.replace("\nprimary =", "\nremoved-primary =");
        std::fs::write(&path, &missing).unwrap();
        let error = check_tokens(project.path(), &token_config(), &registry)
            .unwrap_err()
            .to_string();
        for expected in ["src/theme.toml", "table=light", "table=dark", "primary"] {
            assert!(error.contains(expected), "{error}");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), missing);
        assert_eq!(
            std::fs::read_dir(project.path().join("src"))
                .unwrap()
                .count(),
            1
        );
    }
    #[test]
    fn theme_token_validation_reads_the_declared_destination() {
        let project = tempfile::tempdir().unwrap();
        let config = crate::Config {
            theme: "src/settings/theme.rs".into(),
            ..token_config()
        };
        let registry = token_registry(&["tokens/brand.toml"]);
        let dir = project.path().join("src/settings");
        std::fs::create_dir_all(dir.join("tokens")).unwrap();
        let declared = dir.join("tokens/brand.toml");
        let decoy = dir.join("theme.toml");
        let valid = "[light]\nprimary = '#123'\n[dark]\nprimary = '#456'\n";
        let missing = "[light]\n[dark]\n";
        std::fs::write(&declared, valid).unwrap();
        std::fs::write(&decoy, missing).unwrap();
        check_tokens(project.path(), &config, &registry).unwrap();
        std::fs::write(&declared, missing).unwrap();
        std::fs::write(&decoy, valid).unwrap();
        let error = check_tokens(project.path(), &config, &registry)
            .unwrap_err()
            .to_string();
        for expected in [
            "src/settings/tokens/brand.toml",
            "table=light",
            "table=dark",
            "primary",
        ] {
            assert!(error.contains(expected), "{error}");
        }
        assert_eq!(std::fs::read_to_string(declared).unwrap(), missing);
        assert_eq!(std::fs::read_to_string(decoy).unwrap(), valid);
    }
    #[test]
    fn theme_token_validation_rejects_zero_or_multiple_data_declarations() {
        let project = tempfile::tempdir().unwrap();
        for destinations in [&[][..], &["one.toml", "two.toml"][..]] {
            let registry = token_registry(destinations);
            let error = check_tokens(project.path(), &token_config(), &registry)
                .unwrap_err()
                .to_string();
            assert!(error.contains("theme"), "{error}");
            assert!(error.contains("theme_data"), "{error}");
            assert!(
                error.contains(&format!("found {}", destinations.len())),
                "{error}"
            );
            assert_eq!(std::fs::read_dir(project.path()).unwrap().count(), 0);
        }
    }
}
