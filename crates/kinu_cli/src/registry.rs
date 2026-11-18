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
    #[serde(default)]
    pub kinu_ui_features: Vec<String>,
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
    RustFunction {
        function: String,
        source: String,
    },
    TomlPalette {
        table: String,
        source: String,
    },
    TomlTable {
        table: String,
        source: String,
    },
    TomlValue {
        key: String,
        source: String,
    },
}
impl Binding {
    pub fn source(&self) -> &str {
        match self {
            Self::RustFunction { source, .. }
            | Self::TomlPalette { source, .. }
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
        Binding::TomlPalette { table, .. } => {
            let target = document.get_mut(table)
                .and_then(toml_edit::Item::as_table_mut)
                .with_context(|| format!("Missing TOML template palette {table}"))?;
            for (key, value) in replacement.as_table() {
                let original = target.get(key)
                    .with_context(|| format!("Unknown palette token {table}.{key}"))?;
                target[key] = decorated_toml_value(original, value)?;
            }
        }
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
        Binding::RustFunction { .. } => {
            unreachable!("Rust binding returned above")
        }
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
            ensure!(
                item.name
                    .split('-')
                    .all(|part| syn::parse_str::<syn::Ident>(part).is_ok()),
                "Invalid registry item {}; expected identifiers separated by hyphens",
                item.name
            );
            ensure!(
                names.insert(&item.name),
                "Duplicate registry item {}",
                item.name
            );
            ensure!(
                !item.files.is_empty() || !item.kinu_ui_features.is_empty(),
                "Registry item {} has neither files nor SDK features",
                item.name
            );
            let mut features = BTreeSet::new();
            for feature in &item.kinu_ui_features {
                ensure!(KINU_UI_FEATURES.contains(&feature.as_str()),
                    "Registry item {} requests unknown kinu_ui feature {feature}", item.name);
                ensure!(features.insert(feature), "Registry item {} repeats kinu_ui feature {feature}", item.name);
            }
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
pub(crate) fn byte_offset(source: &str, position: proc_macro2::LineColumn) -> Result<usize> {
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
    let line = source[start..].split('\n').next().context("Missing source span line")?;
    let column = if position.column == line.chars().count() {
        line.len()
    } else {
        line.char_indices().nth(position.column)
            .with_context(|| format!("Invalid source column {}:{}", position.line, position.column))?.0
    };
    let offset = start + column;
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
    let signature = |import: &syn::ItemUse| {
        let mut leaves = Vec::new();
        import_leaves(&import.tree, Vec::new(), &mut leaves);
        leaves.sort();
        (
            import.leading_colon.is_some(),
            import.vis.to_token_stream().to_string(),
            import.attrs.iter().map(|attr| attr.to_token_stream().to_string()).collect::<Vec<_>>(),
            leaves,
        )
    };
    let expected_signature = signature(&expected);
    let parsed = syn::parse_file(source)?;
    let found: Vec<_> = parsed
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Use(import) if signature(import) == expected_signature => {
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
    let import = found[0];
    let span = import.span();
    let start = byte_offset(source, span.start())?;
    let end = byte_offset(source, span.end())?;
    let use_start = byte_offset(source, import.use_token.span.start())?;
    let prefix = &source[start..use_start];
    let absolute = if import.leading_colon.is_some() { "::" } else { "" };
    let formatted = normalize_import_groups(&format!("use crate::{module}::{tail};"))?;
    let parsed_imports = syn::parse_file(&formatted)?;
    let mut declarations = Vec::new();
    for item in parsed_imports.items {
        let syn::Item::Use(item) = item else {
            anyhow::bail!("Formatted registry import contains a non-import declaration");
        };
        let body_start = byte_offset(&formatted, item.use_token.span.end())?;
        let body_end = byte_offset(&formatted, item.span().end())?;
        let body = formatted[body_start..body_end].trim_start();
        declarations.push(format!("{prefix}use {absolute}{body}"));
    }
    let replacement = declarations.join("\n");
    syn::parse_file(&replacement)?;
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
    fn sdk_features_are_validated_and_feature_only_items_are_explicit() {
        let source = "version=2\n[[items]]\nname='feature-block-editor'\nkinu_ui_features=['block-editor']\nregistry_dependencies=[]\nrequired_theme_tokens=[]\nfiles=[]\n";
        let registry = Registry::validate(source, |_| false).unwrap();
        assert_eq!(registry.resolve("feature-block-editor").unwrap()[0].kinu_ui_features, vec!["block-editor"]);
        assert!(Registry::validate(&source.replace("['block-editor']", "['typo-feature']"), |_| false).is_err());
        assert!(Registry::validate(&source.replace("['block-editor']", "[]"), |_| false).is_err());
    }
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
    fn bundled_import_declarations_match_the_distributed_originals() {
        let registry = Registry::bundled().unwrap();
        for item in &registry.items {
            for file in &item.files {
                if file.imports.is_empty() {
                    continue;
                }
                let source = std::str::from_utf8(registry.source(&file.source).unwrap()).unwrap();
                for import in &file.imports {
                    rewrite_import(source, &import.statement, "installed::ui").unwrap_or_else(
                        |error| {
                            panic!(
                                "Registry item {}, source {}: {error:#}",
                                item.name,
                                file.source.display()
                            )
                        },
                    );
                }
            }
        }
    }

    #[test]
    fn bundle_excludes_development_sources_and_rtl_examples() {
        for (path, _) in BUNDLED_FILES {
            assert!(!path.starts_with("reference/"));
            assert!(!path.starts_with("standard/"));
            assert!(!path.starts_with("fonts/"));
            assert!(!(path.starts_with("generated/colors/") && path.ends_with(".rs")));
            assert!(!path.ends_with("/font.rs"));
            assert!(
                ![
                    "catalog.rs",
                    "generate.py",
                    "generated/presets.json",
                    "rtl.rs"
                ]
                .contains(path)
            );
        }
        let registry = Registry::bundled().unwrap();
        let names: Vec<_> = registry
            .resolve("component-button")
            .unwrap()
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["component-foundation", "component-button"],
            "A plain button must not depend on the icon component"
        );
        let names: Vec<_> = registry
            .resolve("component-input")
            .unwrap()
            .iter()
            .map(|item| item.name.as_str())
            .collect();
        assert!(names.contains(&"component-input"));
        assert!(names.iter().all(|name| *name == "theme" || *name == "icon" || name.starts_with("component-") || name.starts_with("utility-")));
        for item in &registry.items {
            assert!(item.name == "theme" || item.name == "icon" || item.name.starts_with("component-") || item.name.starts_with("utility-") || item.name.starts_with("feature-"));
            for file in &item.files {
                assert!(!file.source.starts_with("standard"));
                assert!(file.bindings.iter().all(|binding| !binding.source().starts_with("standard/")));
            }
        }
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
        let hyphenated = Registry::parse(
            &text.replace("name = 'custom'", "name = 'custom-widget'"),
            &SOURCES,
        )
        .unwrap();
        assert_eq!(
            hyphenated.resolve("custom-widget").unwrap()[0].files[0].destination,
            Path::new("custom.rs")
        );
        for name in ["-custom", "custom-", "custom--widget", "../custom"] {
            assert!(
                Registry::parse(
                    &text.replace("name = 'custom'", &format!("name = '{name}'")),
                    &SOURCES
                )
                .is_err(),
                "{name}"
            );
        }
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
        text.push_str("[[items]]\nname = 'component-bubble'\nrequired_theme_tokens = ['primary']\nregistry_dependencies = ['theme']\n[[items.files]]\nsource = 'theme.rs'\ntarget = 'ui'\ndestination = 'button.rs'\nimports = []\nbindings = []\nkind = 'rust'\n");
        Registry::parse(&text, &SOURCES).unwrap()
    }
    fn check_tokens(project: &Path, config: &crate::Config, registry: &Registry) -> Result<()> {
        crate::validate_required_theme_tokens(
            project,
            config,
            registry,
            &registry.resolve("component-bubble")?,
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
        let missing = source.replace("\nforeground =", "\nremoved-foreground =");
        std::fs::write(&path, &missing).unwrap();
        let error = check_tokens(project.path(), &token_config(), &registry)
            .unwrap_err()
            .to_string();
        for expected in ["src/theme.toml", "table=light", "table=dark", "foreground"] {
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

/// Applies non-overlapping AST span replacements without rewriting unrelated source.
pub(crate) fn rewrite_source_spans(
    source: &str,
    edits: Vec<(proc_macro2::Span, String)>,
) -> Result<String> {
    let mut edits = edits
        .into_iter()
        .map(|(span, replacement)| {
            Ok((
                byte_offset(source, span.start())?,
                byte_offset(source, span.end())?,
                replacement,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    edits.sort_by_key(|(start, end, _)| (*start, *end));
    for pair in edits.windows(2) {
        ensure!(
            pair[0].1 <= pair[1].0,
            "Overlapping source transformations at byte {}",
            pair[1].0
        );
    }
    let mut result = source.to_owned();
    for (start, end, replacement) in edits.into_iter().rev() {
        ensure!(
            start <= end && end <= source.len(),
            "Invalid source transformation range {start}..{end}"
        );
        result.replace_range(start..end, &replacement);
    }
    Ok(result)
}

/// Rejects the removed color-snapshot API before any application files are written.
pub(crate) fn validate_theme_color_owner(source: &str) -> Result<()> {
    use syn::visit::Visit;
    struct SnapshotReads(bool);
    impl<'ast> Visit<'ast> for SnapshotReads {
        fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
            if item.ident == "FlowColors" || ((item.ident == "ComponentTheme" || item.ident == "FlowTokens") && item.fields.iter()
                .any(|field| field.ident.as_ref().is_some_and(|name| name == "light" || name == "dark"))) {
                self.0 = true;
            }
            syn::visit::visit_item_struct(self, item);
        }
        fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
            if ty.path.segments.last().is_some_and(|segment| segment.ident == "FlowColors") {
                self.0 = true;
            }
            syn::visit::visit_type_path(self, ty);
        }
    }
    let parsed = syn::parse_file(source).context("Parse installed theme reader")?;
    let mut reads = SnapshotReads(false);
    reads.visit_file(&parsed);
    ensure!(!reads.0,
        "Installed Flow sources use the removed FlowColors / ComponentTheme.light/dark API. Migrate the installed Flow components and theme reader together to the shared Theme before adding components; no application files changed");
    Ok(())
}

/// Adds shared schema fields while preserving application-owned palette fields and code.
pub fn upgrade_theme_source(source: &str, template: &str) -> Result<String> {
    use syn::visit::Visit;
    struct StructExpressions<'a> {
        name: &'a str,
        found: Vec<&'a syn::ExprStruct>,
    }
    impl<'ast> Visit<'ast> for StructExpressions<'ast> {
        fn visit_expr_struct(&mut self, node: &'ast syn::ExprStruct) {
            if node.path.is_ident(self.name) {
                self.found.push(node);
            }
            syn::visit::visit_expr_struct(self, node);
        }
    }
    fn settings_fields(fields: &syn::Fields) -> Vec<&syn::Field> {
        fields
            .iter()
            .filter(|f| {
                f.ident
                    .as_ref()
                    .is_some_and(|name| name == "motion" || name == "components")
            })
            .collect()
    }
    fn schema_type(name: &str) -> bool {
        name == "Theme"
            || name.starts_with("Flow")
            || name.starts_with("Motion")
            || [
                "SyntaxPaletteSettings",
                "ThemeShadowSettings",
                "ThemeBorderRecipe",
                "ThemeBorderSource",
                "ThemeSurfaceReference",
                "ThemeSurfaceSource",
                "ShadowRecipeCache",
                "AnimationProfiles",
                "AnimationSettings",
                "EasingSettings",
                "AnimationProfiles",
                "ComponentSettings",
                "ControlMetricsSettings",
                "EasingProfiles",
                "FontWeightSettings",
                "FontWeightsSettings",
                "NamedColorsSettings",
                "RadiusSettings",
                "ShadowRecipeSettings",
                "ShapeSetting",
                "ShapeSettings",
                "SizeSetting",
                "SizeSettings",
                "SurfaceColorsSettings",
                "SurfaceShadowsSettings",
                "TextMetricsSettings",
                "TransitionSettings",
                "TypeScaleSettings",
                "TypeScaleStepSettings",
            ]
            .contains(&name)
    }
    fn named_item(item: &syn::Item) -> Option<&syn::Ident> {
        match item {
            syn::Item::Struct(item) => Some(&item.ident),
            syn::Item::Enum(item) => Some(&item.ident),
            syn::Item::Fn(item) => Some(&item.sig.ident),
            syn::Item::Type(item) => Some(&item.ident),
            syn::Item::Union(item) => Some(&item.ident),
            syn::Item::Const(item) => Some(&item.ident),
            syn::Item::Static(item) => Some(&item.ident),
            _ => None,
        }
    }
    let installed = syn::parse_file(source).context("Parse application-owned theme source")?;
    let expected = syn::parse_file(template).context("Parse registry theme schema")?;
    let mut edits = Vec::new();
    let mut changed = false;
    for name in ["ThemePalette", "ThemeFile"] {
        let current = installed
            .items
            .iter()
            .find_map(|item| match item {
                syn::Item::Struct(s) if s.ident == name => Some(s),
                _ => None,
            })
            .with_context(|| format!("Theme migration requires struct {name}"))?;
        let target = expected
            .items
            .iter()
            .find_map(|item| match item {
                syn::Item::Struct(s) if s.ident == name => Some(s),
                _ => None,
            })
            .with_context(|| format!("Registry theme is missing {name}"))?;
        for field in settings_fields(&target.fields) {
            if let Some(old) = current.fields.iter().find(|old| old.ident == field.ident) {
                ensure!(
                    old.ty.to_token_stream().to_string() == field.ty.to_token_stream().to_string(),
                    "Theme migration found incompatible {name}.{}: expected {}, found {}; application code was not replaced",
                    field.ident.as_ref().expect("Named setting field"),
                    field.ty.to_token_stream(),
                    old.ty.to_token_stream()
                );
            }
        }
        let missing = settings_fields(&target.fields)
            .into_iter()
            .filter(|field| !current.fields.iter().any(|old| old.ident == field.ident))
            .collect::<Vec<_>>();
        if missing.is_empty() {
            continue;
        }
        let syn::Fields::Named(fields) = &current.fields else {
            anyhow::bail!("Theme migration requires named fields in {name}");
        };
        let separator = if fields.named.is_empty() || fields.named.trailing_punct() {
            ""
        } else {
            ","
        };
        let values = missing
            .iter()
            .map(|field| format!("{},", field.to_token_stream()))
            .collect::<String>();
        edits.push((
            fields.brace_token.span.close(),
            format!("{separator}\n{values}\n}}"),
        ));
        changed = true;
    }
    let roots_changed = changed;
    for item in &expected.items {
        let syn::Item::Struct(target) = item else {
            continue;
        };
        let name = target.ident.to_string();
        if !schema_type(&name) {
            continue;
        }
        let Some(current) = installed
            .items
            .iter()
            .find(|item| named_item(item) == Some(&target.ident))
        else {
            continue;
        };
        let syn::Item::Struct(current) = current else {
            anyhow::bail!(
                "Theme schema name {name} is not a struct; application code was not replaced"
            );
        };
        if name == "Theme" {
            let syn::Fields::Named(fields) = &current.fields else { anyhow::bail!("Theme migration requires named Theme fields"); };
            for pair in fields.named.pairs() {
                let field = pair.value();
                if field.ident.as_ref().is_some_and(|name| ["hover", "active", "tint", "tint_hover"].contains(&name.to_string().as_str())) {
                    ensure!(field.ty.to_token_stream().to_string() == "ThemeColor", "Legacy Theme state color has a customized type; no application code was replaced");
                    edits.push((pair.to_token_stream().span(), String::new()));
                }
            }
        }
        if name == "ComponentSettings" {
            let syn::Fields::Named(fields) = &current.fields else {
                anyhow::bail!("Theme migration requires named fields in {name}");
            };
            for pair in fields.named.pairs() {
                let field = pair.value();
                if field.ident.as_ref().is_some_and(|name| name == "light" || name == "dark") {
                    ensure!(field.ty.to_token_stream().to_string() == "FlowExtraColorsSettings",
                        "Theme migration found an incompatible legacy color owner; no application code was replaced");
                    edits.push((pair.to_token_stream().span(), String::new()));
                }
            }
        }
        if name == "FlowExtraColorsSettings" {
            let syn::Fields::Named(fields) = &current.fields else {
                anyhow::bail!("Theme migration requires named fields in {name}");
            };
            for pair in fields.named.pairs() {
                let field = pair.value();
                if field.ident.as_ref().is_some_and(|name| name == "fluid_accent") {
                    ensure!(field.ty.to_token_stream().to_string() == "ThemeColor",
                        "Theme migration found incompatible FlowExtraColorsSettings.fluid_accent; application code was not replaced");
                    edits.push((pair.to_token_stream().span(), String::new()));
                }
            }
        }
        for field in target.fields.iter() {
            if let Some(previous) = current
                .fields
                .iter()
                .find(|previous| previous.ident == field.ident)
            {
                ensure!(
                    previous.ty.to_token_stream().to_string()
                        == field.ty.to_token_stream().to_string(),
                    "Theme migration found incompatible {name}.{}: expected {}, found {}; application code was not replaced",
                    field.ident.as_ref().context("Named settings field")?,
                    field.ty.to_token_stream(),
                    previous.ty.to_token_stream()
                );
            }
        }
        let missing = target
            .fields
            .iter()
            .filter(|field| {
                !current
                    .fields
                    .iter()
                    .any(|previous| previous.ident == field.ident)
            })
            .collect::<Vec<_>>();
        if missing.is_empty() {
            continue;
        }
        let syn::Fields::Named(fields) = &current.fields else {
            anyhow::bail!(
                "Theme migration requires named fields in {name}; application code was not replaced"
            );
        };
        let separator = if fields.named.is_empty() || fields.named.trailing_punct() {
            ""
        } else {
            ","
        };
        let values = missing
            .iter()
            .map(|field| format!("{},", field.to_token_stream()))
            .collect::<String>();
        edits.push((
            fields.brace_token.span.close(),
            format!("{separator}\n{values}\n}}"),
        ));
    }
    if roots_changed {
        let current_load = installed
            .items
            .iter()
            .find_map(|item| match item {
                syn::Item::Fn(f) if f.sig.ident == "load" => Some(f),
                _ => None,
            })
            .context("Theme migration requires load")?;
        let target_load = expected
            .items
            .iter()
            .find_map(|item| match item {
                syn::Item::Fn(f) if f.sig.ident == "load" => Some(f),
                _ => None,
            })
            .context("Registry theme is missing load")?;
        let mut current = StructExpressions {
            name: "ThemePalette",
            found: Vec::new(),
        };
        current.visit_item_fn(current_load);
        let mut target = StructExpressions {
            name: "ThemePalette",
            found: Vec::new(),
        };
        target.visit_item_fn(target_load);
        ensure!(
            current.found.len() == 1 && target.found.len() == 1,
            "Theme migration requires one explicit ThemePalette construction in load; merge the shared settings schema manually"
        );
        let construction = current.found[0];
        let missing = target.found[0].fields.iter().filter(|field| matches!(&field.member, syn::Member::Named(name) if name == "motion" || name == "components")).filter(|field| !construction.fields.iter().any(|old| old.member.to_token_stream().to_string() == field.member.to_token_stream().to_string())).collect::<Vec<_>>();
        if !missing.is_empty() {
            ensure!(
                construction.rest.is_none(),
                "Theme load uses struct update syntax; merge shared settings manually"
            );
            let separator =
                if construction.fields.is_empty() || construction.fields.trailing_punct() {
                    ""
                } else {
                    ","
                };
            let values = missing
                .iter()
                .map(|field| format!("{},", field.to_token_stream()))
                .collect::<String>();
            edits.push((
                construction.brace_token.span.close(),
                format!("{separator}\n{values}\n}}"),
            ));
        }
        for item in &installed.items {
            let syn::Item::Impl(block) = item else {
                continue;
            };
            if block.self_ty.to_token_stream().to_string() != "ThemePalette" {
                continue;
            }
            for method in &block.items {
                let syn::ImplItem::Fn(method) = method else {
                    continue;
                };
                if method.sig.ident != "with_font_sans" {
                    continue;
                }
                let mut expressions = StructExpressions {
                    name: "Self",
                    found: Vec::new(),
                };
                expressions.visit_block(&method.block);
                ensure!(
                    expressions.found.len() == 1,
                    "Theme migration requires one Self construction in with_font_sans"
                );
                let expression = expressions.found[0];
                if expression.rest.is_none() {
                    let separator =
                        if expression.fields.is_empty() || expression.fields.trailing_punct() {
                            ""
                        } else {
                            ","
                        };
                    edits.push((
                        expression.brace_token.span.close(),
                        format!("{separator}\n..self\n}}"),
                    ));
                }
            }
        }
    }
    let mut additions = String::new();
    for item in &expected.items {
        if let syn::Item::Impl(block) = item {
            let name = block.self_ty.to_token_stream().to_string();
            if schema_type(&name)
                && !installed
                    .items
                    .iter()
                    .any(|item| named_item(item).is_some_and(|ident| ident == name.as_str()))
            {
                let span = item.span();
                additions.push_str(
                    &template
                        [byte_offset(template, span.start())?..byte_offset(template, span.end())?],
                );
                additions.push('\n');
            }
            continue;
        }
        let name = named_item(item).map(ToString::to_string);
        let Some(name) = name else {
            continue;
        };
        let schema_item = schema_type(&name)
            || [
                "deserialize_finite_number",
                "deserialize_nonnegative_number",
                "deserialize_positive_number",
                "deserialize_positive_millis",
                "deserialize_positive_animation",
                "deserialize_bounce",
                "deserialize_unit_number",
                "deserialize_opacity",
                "resolve_theme_border",
                "resolve_theme_surface_references",
                "validate_component_settings",
            ]
            .contains(&name.as_str());
        if !schema_item {
            continue;
        }
        if let Some(current) = installed
            .items
            .iter()
            .find(|current| named_item(current).is_some_and(|ident| ident == name.as_str()))
        {
            ensure!(
                std::mem::discriminant(current) == std::mem::discriminant(item),
                "Theme schema name {name} has an incompatible declaration; application code was not replaced"
            );
            continue;
        }
        let span = item.span();
        additions.push_str(
            &template[byte_offset(template, span.start())?..byte_offset(template, span.end())?],
        );
        additions.push('\n');
    }
    for block in expected.items.iter().filter_map(|item| match item {
        syn::Item::Impl(b) if b.trait_.is_none() && b.self_ty.to_token_stream().to_string() == "Theme" => Some(b), _ => None,
    }) {
        for method in block.items.iter().filter_map(|item| match item {
            syn::ImplItem::Fn(m) if ["hover", "active", "tint", "tint_hover", "syntax_style", "syntax_highlights"].contains(&m.sig.ident.to_string().as_str()) => Some(m), _ => None,
        }) {
            let old = installed.items.iter().filter_map(|item| match item {
                syn::Item::Impl(b) if b.trait_.is_none() && b.self_ty.to_token_stream().to_string() == "Theme" => Some(b), _ => None,
            }).flat_map(|b| &b.items).find_map(|item| match item {
                syn::ImplItem::Fn(m) if m.sig.ident == method.sig.ident => Some(m), _ => None,
            });
            if let Some(old) = old {
                ensure!(old.to_token_stream().to_string() == method.to_token_stream().to_string(), "Theme.{} is customized; merge the overlay recipe explicitly; no application code was replaced", method.sig.ident);
            } else {
                let span = method.span();
                additions.push_str("\nimpl Theme {\n");
                additions.push_str(&template[byte_offset(template, span.start())?..byte_offset(template, span.end())?]);
                additions.push_str("\n}\n");
            }
        }
    }
    if let Some(target) = expected.items.iter().find_map(|item| match item {
        syn::Item::Fn(f) if f.sig.ident == "decode_theme" => Some(f), _ => None,
    }) {
        let current = installed.items.iter().find_map(|item| match item {
            syn::Item::Fn(f) if f.sig.ident == "decode_theme" => Some(f), _ => None,
        }).context("Theme loader requires decode_theme; no application code was replaced")?;
        let target_hooks = target.block.stmts.get(..2).context("Registry decode_theme requires both reference hooks")?;
        let mut calls = Vec::new();
        struct RecipeCalls<'a>(&'a mut Vec<syn::ExprCall>);
        impl<'ast> syn::visit::Visit<'ast> for RecipeCalls<'_> {
            fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
                if matches!(&*call.func, syn::Expr::Path(path) if path.path.is_ident("resolve_theme_border") || path.path.is_ident("resolve_theme_surface_references")) {
                    self.0.push(call.clone());
                }
                syn::visit::visit_expr_call(self, call);
            }
        }
        RecipeCalls(&mut calls).visit_item_fn(current);
        let present = calls.len();
        ensure!(present <= target_hooks.len(),
            "Customized theme reference hooks require an explicit migration; no application code was replaced");
        let missing = target_hooks.len() - present;
        ensure!(current.block.stmts.iter().take(present).map(|stmt| stmt.to_token_stream().to_string())
            .eq(target_hooks[missing..].iter().map(|stmt| stmt.to_token_stream().to_string())),
            "Customized theme reference hooks require an explicit migration; no application code was replaced");
        if missing > 0 {
            ensure!(current.sig.to_token_stream().to_string() == target.sig.to_token_stream().to_string(),
                "Customized decode_theme signature requires an explicit recipe migration; no application code was replaced");
            let hooks = target_hooks[..missing].iter().map(|stmt| stmt.to_token_stream().to_string()).collect::<Vec<_>>().join("\n");
            edits.push((current.block.brace_token.span.open(), format!("{{\n{hooks}\n")));
        }
    }
    if edits.is_empty() && additions.is_empty() {
        return Ok(source.to_owned());
    }
    let mut updated = rewrite_source_spans(source, edits)?;
    if !additions.is_empty() {
        updated.push('\n');
        updated.push_str(&additions);
    }
    syn::parse_file(&updated).context("Parse migrated application theme")?;
    Ok(updated)
}

impl Registry {
    /// Maps canonical component modules to their common installation modules.
    pub(crate) fn public_component_modules(&self) -> Result<std::collections::BTreeMap<String, String>> {
        let mut modules = std::collections::BTreeMap::new();
        for item in &self.items {
            let Some(name) = item.name.strip_prefix("component-") else {
                continue;
            };
            if matches!(name, "foundation" | "selection" | "input-surface" | "table-style") {
                continue;
            }
            let public = if name == "dropdown" {
                "dropdown-menu"
            } else {
                name
            };
            for file in &item.files {
                if file.target != Target::Ui || file.kind != FileKind::Rust {
                    continue;
                }
                let module = file
                    .source
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .with_context(|| {
                        format!("Invalid component module source {}", file.source.display())
                    })?;
                ensure!(
                    file.source.parent() == Some(Path::new("")),
                    "Canonical component source must be directly under registry/: {}",
                    file.source.display()
                );
                ensure!(
                    modules
                        .insert(module.to_owned(), public.replace('-', "_"))
                        .is_none(),
                    "Duplicate public component module {module}"
                );
            }
        }
        Ok(modules)
    }

    /// Projects public components and utilities through one dependency closure.
    pub(crate) fn project_public_distribution(&mut self, name: &str) -> Result<String> {
        let modules = self.public_component_modules()?;
        let selected = self
            .items
            .iter()
            .find(|item| {
                if let Some(feature_name) = item.name.strip_prefix("feature-") {
                    return feature_name == name;
                }
                if let Some(utility_name) = item.name.strip_prefix("utility-") {
                    return utility_name == name;
                }
                let Some(component_name) = item.name.strip_prefix("component-") else {
                    return false;
                };
                let public = if component_name == "dropdown" {
                    "dropdown-menu"
                } else {
                    component_name
                };
                public == name
                    && item.files.iter().any(|file| {
                        file.source
                            .file_stem()
                            .and_then(|stem| stem.to_str())
                            .is_some_and(|stem| modules.contains_key(stem))
                    })
            })
            .map(|item| item.name.clone())
            .with_context(|| format!("Unknown component or utility {name}"))?;
        for item in &mut self.items {
            if !item.name.starts_with("component-") {
                continue;
            }
            for file in &mut item.files {
                if file.target != Target::Ui || file.kind != FileKind::Rust {
                    continue;
                }
                let module = file
                    .source
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .with_context(|| format!("Invalid component source {}", file.source.display()))?;
                if let Some(public) = modules.get(module) {
                    file.destination = format!("{public}.rs").into();
                }
            }
        }
        let mut destinations = std::collections::BTreeMap::new();
        for item in self.resolve(&selected)? {
            for file in &item.files {
                let key = (format!("{:?}", file.target), file.destination.clone());
                if let Some(previous) = destinations.insert(key, &file.source) {
                    anyhow::bail!(
                        "Conflicting dependency sources {} and {} target {}",
                        previous.display(),
                        file.source.display(),
                        file.destination.display()
                    );
                }
            }
        }
        Ok(selected)
    }
}

fn projected_module_prefix(
    names: &[String],
    ui: &[String],
    modules: &std::collections::BTreeMap<String, String>,
) -> Option<(usize, Vec<String>)> {
    if names.first().is_some_and(|name| name == "super") && names.len() >= 2 {
        let mut replacement = vec!["crate".to_owned()];
        replacement.extend_from_slice(ui);
        if let Some(public) = modules.get(&names[1]) {
            replacement.push(public.clone());
        } else if let Some(utility) = utility_module(&names[1]) {
            replacement.extend(["utils".to_owned(), utility.to_owned()]);
        } else {
            return None;
        }
        return Some((2, replacement));
    }
    let target = std::iter::once("crate".to_owned())
        .chain(ui.iter().cloned())
        .collect::<Vec<_>>();
    let source = vec!["crate".to_owned(), "ui".to_owned()];
    for root in [&target, &source] {
        if !names.starts_with(root) || names.len() <= root.len() { continue; }
        let module_index = root.len();
        let component_index = if names[module_index] == "components" { module_index + 1 } else { module_index };
        let Some(module) = names.get(component_index) else { continue; };
        let mut replacement = target.clone();
        if let Some(public) = modules.get(module) {
            replacement.push(public.clone());
        } else if let Some(utility) = utility_module(module) {
            replacement.extend(["utils".to_owned(), utility.to_owned()]);
        } else if module == "utils" {
            replacement.push("utils".to_owned());
        } else {
            continue;
        }
        if names[..component_index + 1] != replacement {
            return Some((component_index + 1, replacement));
        }
    }
    None
}

fn utility_module(module: &str) -> Option<&str> {
    match module {
        "tokens" | "presentation" => Some("presentation"),
        "motion" | "hover" | "selection" | "input_surface" | "table_style" | "shimmer" | "scroll_fade" => Some(module),
        _ => None,
    }
}

fn import_leaves(
    tree: &syn::UseTree,
    prefix: Vec<String>,
    leaves: &mut Vec<(Vec<String>, Option<String>)>,
) {
    match tree {
        syn::UseTree::Path(path) => {
            let mut prefix = prefix;
            prefix.push(path.ident.to_string());
            import_leaves(&path.tree, prefix, leaves);
        }
        syn::UseTree::Group(group) => {
            for child in &group.items {
                import_leaves(child, prefix.clone(), leaves);
            }
        }
        syn::UseTree::Name(name) => {
            let mut prefix = prefix;
            prefix.push(name.ident.to_string());
            leaves.push((prefix, None));
        }
        syn::UseTree::Rename(rename) => {
            let mut prefix = prefix;
            prefix.push(rename.ident.to_string());
            leaves.push((prefix, Some(rename.rename.to_string())));
        }
        syn::UseTree::Glob(_) => {
            let mut prefix = prefix;
            prefix.push("*".into());
            leaves.push((prefix, None));
        }
    }
}

fn token_ranges(
    tokens: proc_macro2::TokenStream,
    ranges: &mut Vec<(usize, usize)>,
    source: &str,
) -> Result<()> {
    for token in tokens {
        if let proc_macro2::TokenTree::Group(group) = token {
            ranges.push((
                byte_offset(source, group.span_open().start())?,
                byte_offset(source, group.span_open().end())?,
            ));
            token_ranges(group.stream(), ranges, source)?;
            ranges.push((
                byte_offset(source, group.span_close().start())?,
                byte_offset(source, group.span_close().end())?,
            ));
        } else {
            ranges.push((
                byte_offset(source, token.span().start())?,
                byte_offset(source, token.span().end())?,
            ));
        }
    }
    Ok(())
}

fn source_comments(
    source: &str,
    tokens: proc_macro2::TokenStream,
    span: proc_macro2::Span,
) -> Result<String> {
    let mut ranges = Vec::new();
    token_ranges(tokens, &mut ranges, source)?;
    let start = byte_offset(source, span.start())?;
    let end = byte_offset(source, span.end())?;
    ranges.retain(|(from, to)| *from >= start && *to <= end);
    ranges.sort_unstable();
    let mut comments = String::new();
    for pair in ranges.windows(2) {
        if pair[0].1 < pair[1].0 {
            let gap = &source[pair[0].1..pair[1].0];
            if !gap.trim().is_empty() {
                comments.push_str(gap);
                comments.push('\n');
            }
        }
    }
    Ok(comments)
}

/// Moves component references to the public root while retaining Flow helper modules.
pub(crate) fn project_public_source(
    source: &str,
    ui_module: &str,
    modules: &std::collections::BTreeMap<String, String>,
) -> Result<String> {
    use syn::visit::Visit;
    struct Projection<'a> {
        source: &'a str,
        ui: Vec<String>,
        modules: &'a std::collections::BTreeMap<String, String>,
        edits: Vec<(proc_macro2::Span, String)>,
        error: Option<anyhow::Error>,
    }
    impl<'ast> Visit<'ast> for Projection<'_> {
        fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
            let mut leaves = Vec::new();
            import_leaves(&item.tree, Vec::new(), &mut leaves);
            let mut changed = false;
            let mut imports = Vec::new();
            for (names, alias) in leaves {
                let names = if let Some((consumed, mut replacement)) =
                    projected_module_prefix(&names, &self.ui, self.modules)
                {
                    replacement.extend_from_slice(&names[consumed..]);
                    changed = true;
                    replacement
                } else {
                    names
                };
                let mut statement = names.join("::");
                if let Some(alias) = alias {
                    statement.push_str(&format!(" as {alias}"));
                }
                match syn::parse_str::<syn::UseTree>(&statement) {
                    Ok(_) => {}
                    Err(error) => {
                        self.error = Some(error.into());
                        return;
                    }
                }
                let start = byte_offset(self.source, item.span().start());
                let use_start = byte_offset(self.source, item.use_token.span.start());
                let prefix = match (start, use_start) {
                    (Ok(start), Ok(end)) => &self.source[start..end],
                    (Err(error), _) | (_, Err(error)) => {
                        self.error = Some(error);
                        return;
                    }
                };
                let absolute = if item.leading_colon.is_some() {
                    "::"
                } else {
                    ""
                };
                imports.push(format!("{prefix}use {absolute}{statement};"));
            }
            if changed {
                match source_comments(self.source, item.to_token_stream(), item.span()) {
                    Ok(comments) => self
                        .edits
                        .push((item.span(), format!("{comments}{}", imports.join("\n")))),
                    Err(error) => self.error = Some(error),
                }
            }
        }
        fn visit_path(&mut self, path: &'ast syn::Path) {
            let names = path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect::<Vec<_>>();
            if let Some((consumed, replacement)) =
                projected_module_prefix(&names, &self.ui, self.modules)
            {
                let first = path
                    .segments
                    .first()
                    .expect("Matched nonempty path")
                    .ident
                    .span();
                let last = path.segments[consumed - 1].ident.span();
                match first.join(last) {
                    Some(span) => {
                        match source_comments(self.source, path.to_token_stream(), span) {
                            Ok(comments) => self
                                .edits
                                .push((span, format!("{comments}{}", replacement.join("::")))),
                            Err(error) => self.error = Some(error),
                        }
                    }
                    None => {
                        self.error = Some(anyhow::anyhow!("Cannot join Flow path source spans"))
                    }
                }
            }
            syn::visit::visit_path(self, path);
        }
    }
    let parsed = syn::parse_file(source)?;
    let ui: syn::Path = syn::parse_str(ui_module)?;
    let mut projection = Projection {
        source,
        ui: ui
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect(),
        modules,
        edits: Vec::new(),
        error: None,
    };
    projection.visit_file(&parsed);
    if let Some(error) = projection.error {
        return Err(error);
    }
    let result = rewrite_source_spans(source, projection.edits)?;
    normalize_import_groups(&result)
}

/// Groups adjacent private imports by module without changing declarations or comments.
fn normalize_import_groups(source: &str) -> Result<String> {
    let parsed = syn::parse_file(source)?;
    let mut edits = Vec::new();
    let mut index = 0;
    while index < parsed.items.len() {
        let first = index;
        let mut previous_end = None;
        let mut groups = std::collections::BTreeMap::<Vec<String>, Vec<String>>::new();
        while let Some(syn::Item::Use(item)) = parsed.items.get(index) {
            if !item.attrs.is_empty()
                || !matches!(item.vis, syn::Visibility::Inherited)
                || item.leading_colon.is_some()
            {
                break;
            }
            let start = byte_offset(source, item.span().start())?;
            let end = byte_offset(source, item.span().end())?;
            if previous_end.is_some_and(|previous| !source[previous..start].trim().is_empty())
                || !source_comments(source, item.to_token_stream(), item.span())?
                    .trim()
                    .is_empty()
            {
                break;
            }
            let mut leaves = Vec::new();
            import_leaves(&item.tree, Vec::new(), &mut leaves);
            for (mut names, alias) in leaves {
                let name = names.pop().expect("An import has a terminal name");
                let name = match alias {
                    Some(alias) => format!("{name} as {alias}"),
                    None => name,
                };
                groups.entry(names).or_default().push(name);
            }
            previous_end = Some(end);
            index += 1;
        }
        if index == first {
            index += 1;
            continue;
        }
        let mut imports = Vec::new();
        for (prefix, mut names) in groups {
            names.sort();
            let module = if prefix.is_empty() {
                String::new()
            } else {
                format!("{}::", prefix.join("::"))
            };
            let statement = if names.len() == 1 {
                format!("use {module}{};", names[0])
            } else {
                let line = format!("use {module}{{{}}};", names.join(", "));
                if line.len() <= 100 {
                    line
                } else {
                    format!("use {module}{{\n    {},\n}};", names.join(",\n    "))
                }
            };
            imports.push(statement);
        }
        let span = parsed.items[first]
            .span()
            .join(parsed.items[index - 1].span())
            .ok_or_else(|| anyhow::anyhow!("Cannot join adjacent import source spans"))?;
        edits.push((span, imports.join("\n")));
    }
    let result = rewrite_source_spans(source, edits)?;
    syn::parse_file(&result)?;
    Ok(result)
}

#[cfg(test)]
mod public_component_projection_tests {
    use super::*;
    #[test]
    fn declared_import_matching_survives_rustfmt_grouping_and_rejects_duplicates() {
        let source = "use crate::ui::{button::Button,\n input::Input,};\nfn retained() {}\n";
        let declaration = "use crate::ui::{input::Input, button::Button};";
        let actual = rewrite_import(source, declaration, "widgets").unwrap();
        assert!(actual.contains("crate::widgets::"));
        assert!(actual.ends_with("fn retained() {}\n"));
        let duplicated = format!("{source}\n{declaration}");
        assert!(rewrite_import(&duplicated, declaration, "widgets").unwrap_err().to_string().contains("found 2"));
    }
    #[test]
    fn import_rewrite_preserves_export_visibility_and_conditional_attributes() {
        for prefix in ["pub ", "pub(crate) ", "pub(super) ", "pub(in crate::parent) ", "#[cfg(feature = \"optional\")]\npub "] {
            let declaration = format!("{prefix}use crate::ui::utils::scroll_fade::paint_scroll_fade;");
            let source = format!("// Keep export ownership.\n{declaration}\nfn retained() {{}}\n");
            let actual = rewrite_import(&source, &declaration, "design::controls").unwrap();
            let import: syn::ItemUse = syn::parse_str(&declaration).unwrap();
            let parsed = syn::parse_file(&actual).unwrap();
            let syn::Item::Use(rewritten) = &parsed.items[0] else { panic!("Rewritten import"); };
            assert_eq!(rewritten.vis.to_token_stream().to_string(), import.vis.to_token_stream().to_string(), "{actual}");
            assert_eq!(rewritten.attrs.iter().map(|attr| attr.to_token_stream().to_string()).collect::<Vec<_>>(), import.attrs.iter().map(|attr| attr.to_token_stream().to_string()).collect::<Vec<_>>(), "{actual}");
            assert!(actual.contains("crate::design::controls::"), "{actual}");
            assert!(actual.starts_with("// Keep export ownership.\n"));
            assert!(actual.ends_with("fn retained() {}\n"));
        }
    }

    #[test]
    fn grouped_public_imports_keep_visibility_and_attributes_after_formatting() {
        let declaration = "#[cfg(feature = \"optional\")]\npub(crate) use crate::ui::{button::Button, input::Input};";
        let actual = rewrite_import(declaration, declaration, "design::controls").unwrap();
        assert_eq!(actual, "#[cfg(feature = \"optional\")]\npub(crate) use crate::design::controls::button::Button;\n#[cfg(feature = \"optional\")]\npub(crate) use crate::design::controls::input::Input;");
        let parsed = syn::parse_file(&actual).unwrap();
        assert_eq!(parsed.items.len(), 2);
    }

    #[test]
    fn public_scroll_fade_reexport_survives_import_rewrite_and_projection() {
        let private = "use crate::ui::utils::scroll_fade::scroll_fade as viewport_fade;";
        let public = "pub use crate::ui::utils::scroll_fade::paint_scroll_fade;";
        let source = format!("{private}\n{public}\n");
        for ui in ["ui", "design::controls"] {
            let actual = rewrite_import(&source, private, ui).unwrap();
            let actual = rewrite_import(&actual, public, ui).unwrap();
            let actual = project_public_source(&actual, ui, &std::collections::BTreeMap::new()).unwrap();
            let parsed = syn::parse_file(&actual).unwrap();
            let imports = parsed.items.iter().filter_map(|item| match item { syn::Item::Use(item) => Some(item), _ => None }).collect::<Vec<_>>();
            assert_eq!(imports.len(), 2, "Public reexports must not be merged into private imports: {actual}");
            let exported = imports.iter().find(|item| matches!(item.vis, syn::Visibility::Public(_))).expect("Public painter reexport");
            assert!(exported.tree.to_token_stream().to_string().contains("paint_scroll_fade"));
            let private = imports.iter().find(|item| matches!(item.vis, syn::Visibility::Inherited)).expect("Private default fade alias");
            assert!(private.tree.to_token_stream().to_string().contains("viewport_fade"));
            assert!(actual.contains(&format!("pub use crate::{ui}::utils::scroll_fade::paint_scroll_fade;")), "{actual}");
            assert_eq!(project_public_source(&actual, ui, &std::collections::BTreeMap::new()).unwrap(), actual);
        }
    }

    #[test]
    fn projected_imports_are_grouped_without_token_spacing_and_remain_idempotent() {
        let modules = [
            ("button".into(), "button".into()),
            ("dropdown".into(), "dropdown_menu".into()),
        ]
        .into_iter()
        .collect();
        let source = "use crate::ui::components::button::{Button, ButtonVariant};\nuse crate::ui::components::dropdown::{DropdownStyle, dropdown_menu};\nuse crate::ui::utils::presentation::ComponentTheme;\nfn retained() {}\n";
        let actual = project_public_source(source, "ui", &modules).unwrap();
        assert!(
            actual.contains("use crate::ui::button::{Button, ButtonVariant};"),
            "{actual}"
        );
        assert!(
            actual.contains("use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu};"),
            "{actual}"
        );
        assert!(actual.contains("use crate::ui::utils::presentation::ComponentTheme;"));
        assert!(!actual.contains("crate ::"));
        assert!(actual.ends_with("fn retained() {}\n"));
        assert_eq!(
            project_public_source(&actual, "ui", &modules).unwrap(),
            actual
        );
    }

    #[test]
    fn grouping_preserves_conditional_imports_aliases_and_comment_boundaries() {
        let source = "#[cfg(feature = \"optional\")]\nuse crate::ui::button::Button;\nuse gpui::App as Application;\nuse gpui::Window;\n// Keep this with the next import.\nuse gpui::Context;\npub use gpui::Pixels;\nfn retained() {}\n";
        let actual = normalize_import_groups(source).unwrap();
        assert!(actual.contains("#[cfg(feature = \"optional\")]\nuse crate::ui::button::Button;"));
        assert!(
            actual.contains("use gpui::{App as Application, Window};"),
            "{actual}"
        );
        assert!(actual.contains("// Keep this with the next import.\nuse gpui::Context;"));
        assert!(actual.contains("pub use gpui::Pixels;"));
        assert_eq!(normalize_import_groups(&actual).unwrap(), actual);
    }

    #[test]
    fn projection_handles_mixed_imports_relative_paths_and_keeps_comments_and_literals() {
        let modules = [
            ("button", "button"),
            ("tooltip", "tooltip"),
            ("dropdown", "dropdown_menu"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .collect();
        let source = r#"// Keep source comment.
use crate::design::controls::components::{button::Button, /* Keep import comment. */ tokens::ComponentTheme, dropdown::DropdownStyle};
use crate::design::controls::{components::{tooltip::tooltip, motion::TimedValue}, icon::Icon};
use super::tokens::ThemeScheme;
use crate::design::controls::components::button as action;
fn keep(value: super /* Keep path comment. */ ::tokens::FlowColors) { super::tooltip::tooltip(); let literal = "crate::design::controls::components::button::Button"; }
"#;
        let actual = project_public_source(source, "design::controls", &modules).unwrap();
        assert!(actual.contains("// Keep source comment."));
        assert!(actual.contains("/* Keep import comment. */"));
        assert!(actual.contains("/* Keep path comment. */"));
        assert!(actual.contains("\"crate::design::controls::components::button::Button\""));
        let tokens = syn::parse_file(&actual)
            .unwrap()
            .to_token_stream()
            .to_string();
        assert!(tokens.contains("crate :: design :: controls :: button :: Button"));
        assert!(tokens.contains("crate :: design :: controls :: button as action"));
        assert!(tokens.contains("crate :: design :: controls :: dropdown_menu :: DropdownStyle"));
        let mut imports = Vec::new();
        for item in syn::parse_file(&actual).unwrap().items {
            if let syn::Item::Use(item) = item {
                import_leaves(&item.tree, Vec::new(), &mut imports);
            }
        }
        assert!(imports.iter().any(|(path, _)| path.join("::") == "crate::design::controls::utils::presentation::ComponentTheme"));
        assert!(tokens.contains("crate :: design :: controls :: tooltip :: tooltip"));
        assert!(tokens.contains("crate :: design :: controls :: utils :: presentation :: FlowColors"));
    }
    #[test]
    fn projection_rebases_original_qualified_paths_into_a_custom_ui_root() {
        let modules = [("button".to_owned(), "button".to_owned()), ("kbd".to_owned(), "kbd".to_owned())].into_iter().collect();
        let source = r#"// Keep source-owned text and unrelated module paths.
use crate::ui::components::kbd;
fn key(button: crate::ui::button::Button) {
    crate::ui::components::kbd::presentation_with_tokens();
    let _ = crate::ui::components::kbd::KbdSurface::Tooltip;
    let _ = crate::ui::utils::presentation::ComponentTheme::current();
    crate::ui::unrelated::keep();
    let literal = "crate::ui::components::kbd::KbdSurface::Tooltip";
}
"#;
        let actual = project_public_source(source, "design::controls", &modules).unwrap();
        assert!(actual.contains("use crate::design::controls::kbd;"), "{actual}");
        assert!(actual.contains("button: crate::design::controls::button::Button"), "{actual}");
        assert!(actual.contains("crate::design::controls::kbd::presentation_with_tokens()"), "{actual}");
        assert!(actual.contains("crate::design::controls::kbd::KbdSurface::Tooltip"), "{actual}");
        assert!(actual.contains("crate::design::controls::utils::presentation::ComponentTheme::current()"), "{actual}");
        assert!(actual.contains("crate::ui::unrelated::keep()"));
        assert!(actual.contains("\"crate::ui::components::kbd::KbdSurface::Tooltip\""));
        assert_eq!(project_public_source(&actual, "design::controls", &modules).unwrap(), actual);
    }

    #[test]
    fn overlapping_source_edits_are_rejected() {
        let source = "fn kept() {}";
        let parsed = syn::parse_file(source).unwrap();
        let span = parsed.items[0].span();
        assert!(
            rewrite_source_spans(
                source,
                vec![
                    (span, "fn first() {}".into()),
                    (span, "fn second() {}".into())
                ]
            )
            .unwrap_err()
            .to_string()
            .contains("Overlapping")
        );
    }
    #[test]
    fn public_utilities_keep_their_shared_destination_and_have_no_theme_dependency() {
        for name in ["shimmer", "scroll-fade"] {
            let mut registry = Registry::bundled().unwrap();
            let selected = registry.project_public_distribution(name).unwrap();
            assert_eq!(selected, format!("utility-{name}"));
            let items = registry.resolve(&selected).unwrap();
            assert_eq!(items.len(), 1, "A native utility needs no styled component foundation");
            let item = items[0];
            assert!(item.required_theme_tokens.is_empty());
            assert_eq!(item.files.len(), 1);
            assert_eq!(item.files[0].target, Target::Ui);
            assert_eq!(item.files[0].kind, FileKind::Rust);
            assert_eq!(item.files[0].source, PathBuf::from(format!("utils/{}.rs", name.replace('-', "_"))));
            assert_eq!(item.files[0].destination, item.files[0].source);
        }
        let modules = std::collections::BTreeMap::new();
        let source = "use super::scroll_fade::ScrollFade; fn fade() { crate::ui::utils::shimmer::shimmer(); }";
        let projected = project_public_source(source, "design::controls", &modules).unwrap();
        assert!(projected.contains("use crate::design::controls::utils::scroll_fade::ScrollFade;"));
        assert!(projected.contains("crate::design::controls::utils::shimmer::shimmer()"));
        assert_eq!(project_public_source(&projected, "design::controls", &modules).unwrap(), projected);
    }

    #[test]
    fn every_registered_public_component_has_a_common_destination_and_bound_dependency_closure()
     {
        let registry = Registry::bundled().unwrap();
        let components = registry.public_component_modules().unwrap();
        assert_eq!(components.len(), 63);
        assert_eq!(components.get("dock"), Some(&"dock".to_owned()));
        assert_eq!(components.get("block_editor"), Some(&"block_editor".to_owned()));
        assert_eq!(components.get("text_view"), Some(&"text_view".to_owned()));
        assert_eq!(components.get("table"), Some(&"table".to_owned()));
        assert_eq!(components.get("data_table"), Some(&"data_table".to_owned()));
        assert_eq!(components.get("sidebar"), Some(&"sidebar".to_owned()));
        assert_eq!(components.get("command"), Some(&"command".to_owned()));
        assert_eq!(components.get("editor"), Some(&"editor".to_owned()));
        assert_eq!(components.get("code_block"), Some(&"code_block".to_owned()));
        assert_eq!(components.get("color_picker"), Some(&"color_picker".to_owned()));
        for name in components.values() {
            let mut registry = Registry::bundled().unwrap();
            let selected = registry
                .project_public_distribution(&name.replace('_', "-"))
                .unwrap();
            let items = registry.resolve(&selected).unwrap();
            for item in items {
                for file in &item.files {
                    if file.kind != FileKind::Rust || file.target != Target::Ui {
                        continue;
                    }
                    if let Some(public) = file
                        .source
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .and_then(|stem| components.get(stem))
                    {
                        assert_eq!(file.destination, PathBuf::from(format!("{public}.rs")));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod owned_theme_migration_tests {

    const SHARED_ROOT: &str = "struct ThemePalette { motion: Option<MotionSettings>, components: Option<ComponentSettings> } struct ThemeFile { motion: Option<MotionSettings>, components: Option<ComponentSettings> }";

    #[test]
    fn existing_settings_gain_new_fields_without_replacing_application_code() {
        let application = r#"
#[derive(Clone)]
pub struct TransitionSettings {
    // Application-owned extra field and comment.
    pub custom_duration: u64,
    pub color_ms: u64,
}
fn application_only() -> u64 { 123 }
"#;
        let installed = format!("{SHARED_ROOT}{application}");
        let template = format!(
            "{SHARED_ROOT} pub struct TransitionSettings {{ pub color_ms: u64, pub date_picker_selection_ack_ms: u64 }}"
        );
        let upgraded = super::upgrade_theme_source(&installed, &template).unwrap();
        let parsed = syn::parse_file(&upgraded).unwrap();
        let fields = parsed
            .items
            .iter()
            .find_map(|item| match item {
                syn::Item::Struct(item) if item.ident == "TransitionSettings" => {
                    Some(&item.fields)
                }
                _ => None,
            })
            .unwrap();
        assert!(fields.iter().any(|field| {
            field
                .ident
                .as_ref()
                .is_some_and(|name| name == "date_picker_selection_ack_ms")
        }));
        assert!(upgraded.contains(
            "// Application-owned extra field and comment.\n    pub custom_duration: u64,"
        ));
        assert!(upgraded.contains("fn application_only() -> u64 { 123 }"));
        assert_eq!(
            super::upgrade_theme_source(&upgraded, &template).unwrap(),
            upgraded
        );
    }

    #[test]
    fn an_existing_settings_field_with_an_incompatible_type_is_rejected() {
        let installed =
            format!("{SHARED_ROOT} pub struct TransitionSettings {{ pub color_ms: String }}");
        let template =
            format!("{SHARED_ROOT} pub struct TransitionSettings {{ pub color_ms: u64 }}");
        let error = super::upgrade_theme_source(&installed, &template)
            .unwrap_err()
            .to_string();
        assert!(error.contains("TransitionSettings.color_ms"), "{error}");
        assert!(error.contains("expected u64"), "{error}");
        assert!(
            error.contains("application code was not replaced"),
            "{error}"
        );
    }

    #[test]
    fn incremental_field_migration_applies_to_other_settings_types() {
        let installed =
            format!("{SHARED_ROOT} pub struct AnimationProfiles {{ pub custom: u32 }}");
        let template = format!(
            "{SHARED_ROOT} pub struct AnimationProfiles {{ pub newly_added_ms: u64 }}"
        );
        let upgraded = super::upgrade_theme_source(&installed, &template).unwrap();
        assert!(upgraded.contains("pub custom: u32"));
        let parsed = syn::parse_file(&upgraded).unwrap();
        assert!(parsed.items.iter().any(|item| matches!(item, syn::Item::Struct(item)
            if item.ident == "AnimationProfiles" && item.fields.iter().any(|field| field.ident.as_ref().is_some_and(|name| name == "newly_added_ms")))));
    }

    #[test]
    fn bundled_theme_adds_a_later_transition_field_without_replacing_owned_code() {
        let template = include_str!("../../../registry/theme.rs");
        let declaration = "    pub date_picker_selection_ack_ms: u64,\n";
        assert_eq!(template.matches(declaration).count(), 1);
        let installed = template.replacen(declaration, "", 1)
            + "\nfn application_brand_name() -> &'static str { \"Owned\" }\n";
        let upgraded = super::upgrade_theme_source(&installed, template).unwrap();
        let parsed = syn::parse_file(&upgraded).unwrap();
        assert!(parsed.items.iter().any(|item| matches!(item, syn::Item::Struct(item)
            if item.ident == "TransitionSettings" && item.fields.iter().any(|field| field.ident.as_ref().is_some_and(|name| name == "date_picker_selection_ack_ms")))));
        assert!(upgraded.contains("fn application_brand_name() -> &'static str { \"Owned\" }"));
        assert_eq!(
            super::upgrade_theme_source(&upgraded, template).unwrap(),
            upgraded
        );
    }

    #[test]
    fn incremental_migration_preserves_owned_impls_and_functions_and_adds_new_types() {
        let application = r#"
pub struct FlowExistingSettings { pub custom: u32 }
impl FlowExistingSettings { fn application_method(&self) -> u32 { self.custom } }
fn deserialize_finite_number() -> u64 { 99 }
"#;
        let template_schema = r#"
pub struct FlowExistingSettings { pub added: FlowAddedSettings }
impl FlowExistingSettings { fn template_method() {} }
pub struct FlowAddedSettings { pub enter_ms: u64 }
impl FlowAddedSettings { fn is_active(&self) -> bool { self.enter_ms > 0 } }
fn deserialize_finite_number() -> u64 { 1 }
fn deserialize_positive_number() -> u64 { 2 }
"#;
        let installed = format!("{SHARED_ROOT}{application}");
        let template = format!("{SHARED_ROOT}{template_schema}");
        let upgraded = super::upgrade_theme_source(&installed, &template).unwrap();
        assert!(upgraded.contains(
            "impl FlowExistingSettings { fn application_method(&self) -> u32 { self.custom } }"
        ));
        assert!(!upgraded.contains("fn template_method"));
        assert!(upgraded.contains("fn deserialize_finite_number() -> u64 { 99 }"));
        assert!(upgraded.contains("pub struct FlowAddedSettings { pub enter_ms: u64 }"));
        assert!(upgraded.contains(
            "impl FlowAddedSettings { fn is_active(&self) -> bool { self.enter_ms > 0 } }"
        ));
        assert!(upgraded.contains("fn deserialize_positive_number() -> u64 { 2 }"));
        assert_eq!(
            super::upgrade_theme_source(&upgraded, &template).unwrap(),
            upgraded
        );
    }

    #[test]
    fn conflicting_existing_extension_type_requires_manual_merge() {
        let installed = "struct ThemePalette { motion: Option<String> } struct ThemeFile {}";
        let template = "struct ThemePalette { motion: Option<MotionSettings>, components: Option<ComponentSettings> } struct ThemeFile { motion: Option<MotionSettings>, components: Option<ComponentSettings> }";
        let error = super::upgrade_theme_source(installed, template)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("incompatible ThemePalette.motion"),
            "{error}"
        );
        assert!(
            error.contains("application code was not replaced"),
            "{error}"
        );
    }
}

#[cfg(test)]
mod brand_schema_migration {
    #[test]
    fn shared_brand_migration_preserves_application_owned_legacy_declarations() {
        let template = include_str!("../../../registry/theme.rs");
        assert!(!template.contains("pub struct FlowExtraColorsSettings"));
        let owned = "pub struct FlowExtraColorsSettings { pub fluid_accent: ThemeColor, pub overlay: ThemeColor }";
        let legacy = template.replace("    pub brand: ThemeColor,\n", "") + owned;
        let upgraded = super::upgrade_theme_source(&legacy, template).unwrap();
        let parsed = syn::parse_file(&upgraded).unwrap();
        let fields = |name: &str| parsed.items.iter().find_map(|item| match item {
            syn::Item::Struct(item) if item.ident == name => Some(&item.fields),
            _ => None,
        }).unwrap();
        assert!(fields("Theme").iter().any(|field| field.ident.as_ref().is_some_and(|name| name == "brand")));
        assert!(fields("FlowExtraColorsSettings").iter().any(|field| field.ident.as_ref().is_some_and(|name| name == "fluid_accent")));
        assert!(upgraded.contains(owned));
        assert!(fields("FlowExtraColorsSettings").iter().any(|field| field.ident.as_ref().is_some_and(|name| name == "overlay")));
        assert_eq!(super::upgrade_theme_source(&upgraded, template).unwrap(), upgraded);
    }
}

#[cfg(test)]
mod brand_reader_migration {
    #[test]
    fn current_theme_reader_and_application_comments_are_accepted() {
        let current = include_str!("../../../registry/utils/presentation.rs");
        let owned = current.to_owned() + "\n// Application-owned reader customization.\n";
        super::validate_theme_color_owner(&owned).unwrap();
    }
    #[test]
    fn removed_color_snapshot_types_fail_explicitly() {
        for source in ["struct FlowColors {}", "struct FlowTokens { light: u8 }", "struct ComponentTheme { light: u8 }", "fn custom(colors: &FlowColors) {}"] {
            let error = super::validate_theme_color_owner(source).unwrap_err().to_string();
            assert!(error.contains("removed FlowColors / ComponentTheme.light/dark API"), "{error}");
            assert!(error.contains("no application files changed"), "{error}");
        }
    }
}

#[cfg(test)]
mod shared_color_owner_migration {
    use super::*;
    #[test]
    fn palette_bindings_retain_shared_extensions_and_reject_unknown_keys() {
        let binding = Binding::TomlPalette { table: "light".into(), source: "palette.toml".into() };
        let original = "[light]\nbackground = '#fff'\ninfo = '#123456'\n[light.surfaces]\none = '#fafafa'\n";
        let updated = apply_binding(original, &binding, "background = '#eee'").unwrap();
        let document: toml::Table = toml::from_str(&updated).unwrap();
        assert_eq!(document["light"]["info"].as_str(), Some("#123456"));
        assert_eq!(document["light"]["surfaces"]["one"].as_str(), Some("#fafafa"));
        assert!(apply_binding(original, &binding, "misspelled = '#000'").unwrap_err().to_string().contains("Unknown palette token light.misspelled"));
    }
}

#[cfg(test)]
mod overlay_recipe_migration_tests {
    use super::*;

    #[test]
    fn old_theme_fields_become_recipes_without_removing_owned_code() {
        let template = include_str!("../../../registry/theme.rs");
        let mut installed = template.to_owned();
        for state in ["hover", "active", "tint", "tint_hover"] {
            installed = installed.replacen(&format!("    #[serde(deserialize_with = \"deserialize_opacity\")]\n    pub {state}_opacity: f32,"), &format!("    pub {state}: ThemeColor,"), 1);
            installed = installed.replace(&format!("    pub fn {state}(&self) -> Hsla {{\n        self.overlay.opacity(self.{state}_opacity)\n    }}\n"), "");
        }
        installed.push_str("\n// Application-owned code.\nimpl Theme { pub fn custom_value(&self) -> u32 { 7 } }\n");
        let migrated = upgrade_theme_source(&installed, template).unwrap();
        assert!(migrated.contains("// Application-owned code."));
        assert!(migrated.contains("pub fn custom_value"));
        let parsed = syn::parse_file(&migrated).unwrap();
        let theme = parsed.items.iter().find_map(|item| match item { syn::Item::Struct(s) if s.ident == "Theme" => Some(s), _ => None }).unwrap();
        assert!(!theme.fields.iter().any(|field| field.ident.as_ref().is_some_and(|name| name == "hover")));
        assert!(migrated.contains("pub fn hover(&self) -> Hsla"));
        assert_eq!(upgrade_theme_source(&migrated, template).unwrap(), migrated);
    }

    #[test]
    fn custom_theme_recipe_method_is_not_silently_replaced() {
        let template = include_str!("../../../registry/theme.rs");
        let installed = template.replace("self.overlay.opacity(self.hover_opacity)", "self.overlay.opacity(0.99)");
        assert!(upgrade_theme_source(&installed, template).unwrap_err().to_string().contains("Theme.hover is customized"));
    }

    #[test]
    fn mixed_snapshot_and_theme_ownership_requires_explicit_migration() {
        let mixed = "struct ComponentTheme { light_theme: Theme, dark_theme: Theme, dark: LegacyColors }";
        assert!(validate_theme_color_owner(mixed).unwrap_err().to_string().contains("Migrate the installed Flow components and theme reader together"));
    }
}

#[cfg(test)]
mod syntax_theme_migration_tests {
    #[test]
    fn syntax_schema_migration_is_additive_and_idempotent() {
        let roots = "struct ThemePalette { motion: Option<MotionSettings>, components: Option<ComponentSettings> } struct ThemeFile { motion: Option<MotionSettings>, components: Option<ComponentSettings> }";
        let old = format!("{roots} struct Theme {{ pub brand: ThemeColor }} impl Theme {{ pub fn app_value(&self) -> u8 {{ 7 }} }}");
        let template = format!("{roots} struct Theme {{ pub brand: ThemeColor, pub syntax: SyntaxPaletteSettings }} struct SyntaxPaletteSettings {{ pub keyword: ThemeColor }} impl Theme {{ pub fn syntax_style(&self, name: &str) -> u8 {{ 1 }} pub fn syntax_highlights(&self) -> u8 {{ 2 }} }}");
        let upgraded = super::upgrade_theme_source(&old, &template).unwrap();
        assert!(upgraded.contains("SyntaxPaletteSettings"));
        assert!(upgraded.contains("fn syntax_style"));
        assert!(upgraded.contains("fn syntax_highlights"));
        assert!(upgraded.contains("fn app_value"));
        assert_eq!(super::upgrade_theme_source(&upgraded, &template).unwrap(), upgraded);
        let incompatible = old.replace("pub brand: ThemeColor", "pub brand: ThemeColor, pub syntax: String");
        assert!(super::upgrade_theme_source(&incompatible, &template).unwrap_err().to_string().contains("Theme.syntax"));
    }
}
