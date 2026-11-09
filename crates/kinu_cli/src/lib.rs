mod config;
pub use config::{BaseColor, Config, SdkSource, Style};
mod registry;
use registry::{FileKind, Registry, RegistryFile, Target};
mod workspace;
pub use workspace::init_shared;
mod transaction;
use transaction::{Plan, Transaction};

use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub use registry::MANIFEST as REGISTRY;
pub struct InitOptions {
    pub project: PathBuf,
    pub sdk: SdkSource,
    pub style: Style,
    pub base_color: BaseColor,
    pub root: Option<PathBuf>,
    pub ui: PathBuf,
    pub theme: PathBuf,
}
fn validate_relative(path: &Path) -> Result<()> {
    ensure!(
        !path.as_os_str().is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
        "Expected a relative project path without traversal, got {}",
        path.display()
    );
    Ok(())
}
fn module_segments(path: &Path, root: &Path) -> Result<Vec<String>> {
    validate_relative(path)?;
    validate_relative(root)?;
    let base = root.parent().context("Crate root has no parent")?;
    let relative = path.strip_prefix(base).with_context(|| {
        format!(
            "{} must be below crate root directory {}",
            path.display(),
            base.display()
        )
    })?;
    let mut names = Vec::new();
    for part in relative.components() {
        let text = part
            .as_os_str()
            .to_str()
            .context("Module path must be UTF-8")?;
        let name = text.strip_suffix(".rs").unwrap_or(text);
        syn::parse_str::<syn::Ident>(name)
            .with_context(|| format!("Invalid Rust module name {name} in {}", path.display()))?;
        names.push(name.to_owned());
    }
    ensure!(
        !names.is_empty(),
        "Module path is empty: {}",
        path.display()
    );
    Ok(names)
}
fn validate_config(config: &Config) -> Result<()> {
    ensure!(
        config.version == 2,
        "Unsupported kinu.toml version {}",
        config.version
    );
    ensure!(
        config.theme.extension().is_some_and(|e| e == "rs"),
        "Theme must be a Rust file: {}",
        config.theme.display()
    );
    ensure!(
        config.ui.extension().is_none(),
        "UI path must be a module directory: {}",
        config.ui.display()
    );
    module_segments(&config.theme, &config.root)?;
    module_segments(&config.ui, &config.root)?;
    ensure!(
        config.theme != config.root && !config.theme.starts_with(&config.ui),
        "Theme, UI and crate root paths overlap"
    );
    Ok(())
}
fn read_config(project: &Path) -> Result<Config> {
    let config = Config::read(project)?;
    validate_config(&config)?;
    Ok(config)
}
fn declare(plan: Plan, file: PathBuf, module: &str) -> Result<Plan> {
    let original = plan.content(&file)?.unwrap_or_default();
    let parsed = syn::parse_file(&original)
        .with_context(|| format!("Parse Rust module {}", file.display()))?;
    for item in parsed.items {
        if let syn::Item::Mod(item) = item {
            if item.ident == module {
                ensure!(
                    item.content.is_none() && item.attrs.is_empty(),
                    "Module {module} in {} is inline or has attributes; choose an unmanaged module path",
                    file.display()
                );
                return Ok(plan);
            }
        }
    }
    let separator = if original.is_empty() || original.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let updated = format!("{original}{separator}pub mod {module};\n");
    syn::parse_file(&updated)?;
    plan.stage(file, updated)
}
fn wire(mut plan: Plan, project: &Path, config: &Config, target: &Path) -> Result<Plan> {
    let names = module_segments(target, &config.root)?;
    let mut parent_file = project.join(&config.root);
    let mut directory = parent_file
        .parent()
        .context("Crate root has no directory")?
        .to_owned();
    for (index, name) in names.iter().enumerate() {
        plan = declare(plan, parent_file, name)?;
        if index + 1 < names.len() {
            let flat = directory.join(format!("{name}.rs"));
            directory = directory.join(name);
            let nested = directory.join("mod.rs");
            ensure!(
                !(flat.exists() && nested.exists()),
                "Ambiguous module: {} and {}",
                flat.display(),
                nested.display()
            );
            parent_file = if flat.exists() { flat } else { nested };
        } else {
            break;
        }
    }
    Ok(plan)
}
/// The palette, style and Rust module names used when emitting editable source.
pub struct SourceEnvironment {
    pub style: Style,
    pub base_color: BaseColor,
    pub theme_module: String,
    pub ui_module: String,
}
impl SourceEnvironment {
    pub fn new(style: &str, base_color: &str, theme_module: &str, ui_module: &str) -> Result<Self> {
        use clap::ValueEnum;
        let style = Style::from_str(style, false).map_err(anyhow::Error::msg)?;
        let base_color = BaseColor::from_str(base_color, false).map_err(anyhow::Error::msg)?;
        syn::parse_str::<syn::Path>(theme_module).context("Invalid theme module")?;
        syn::parse_str::<syn::Path>(ui_module).context("Invalid UI module")?;
        Ok(Self {
            style,
            base_color,
            theme_module: theme_module.into(),
            ui_module: ui_module.into(),
        })
    }
    fn from_config(config: &Config) -> Result<Self> {
        Self::new(
            config.style.name(),
            config.base_color.name(),
            &module_segments(&config.theme, &config.root)?.join("::"),
            &module_segments(&config.ui, &config.root)?.join("::"),
        )
    }
}
/// Emits a registry item's complete Rust files using the same transformation as `add`.
pub fn component_sources(name: &str, environment: &SourceEnvironment) -> Result<Vec<String>> {
    let registry = Registry::bundled()?;
    let item = registry
        .items
        .iter()
        .find(|item| item.name == name)
        .with_context(|| format!("Unknown registry item {name}"))?;
    item.files
        .iter()
        .filter(|file| file.kind == FileKind::Rust)
        .map(|file| render(&registry, file, environment))
        .collect()
}
fn render(
    registry: &Registry,
    file: &RegistryFile,
    environment: &SourceEnvironment,
) -> Result<String> {
    let source = config::expand_source(
        file.source
            .to_str()
            .context("Registry source must be UTF-8")?,
        environment.style,
        environment.base_color,
    )?;
    let mut content = String::from_utf8(registry.source(&source)?.to_vec())
        .with_context(|| format!("Registry source must be UTF-8: {}", source.display()))?;
    for import in &file.imports {
        let module = match import.target {
            Target::Theme => &environment.theme_module,
            Target::Ui => &environment.ui_module,
            Target::ThemeAsset | Target::ThemeData => {
                anyhow::bail!("Assets and theme data cannot be Rust imports")
            }
        };
        content = registry::rewrite_import(&content, &import.statement, module)?;
    }
    for binding in &file.bindings {
        let path =
            config::expand_source(binding.source(), environment.style, environment.base_color)?;
        let expression = std::str::from_utf8(registry.source(&path)?)
            .with_context(|| format!("Template expression is not UTF-8: {}", path.display()))?;
        content = registry::apply_binding(&content, binding, expression)?;
    }
    match file.kind {
        FileKind::Rust => {
            syn::parse_file(&content).with_context(|| {
                format!("Invalid registry Rust source {}", file.source.display())
            })?;
        }
        FileKind::Toml => {
            content.parse::<toml_edit::DocumentMut>().with_context(|| {
                format!("Invalid registry TOML source {}", file.source.display())
            })?;
        }
        FileKind::Asset => anyhow::bail!("Binary assets cannot be rendered as source"),
    }
    Ok(content)
}
fn destination(file: &RegistryFile, config: &Config) -> PathBuf {
    match file.target {
        Target::Theme => config.theme.clone(),
        Target::Ui => config.ui.join(&file.destination),
        Target::ThemeAsset | Target::ThemeData => config
            .theme
            .parent()
            .expect("Validated theme parent")
            .join(&file.destination),
    }
}
fn install(
    mut plan: Plan,
    project: &Path,
    config: &Config,
    registry: &Registry,
    file: &RegistryFile,
) -> Result<Plan> {
    let target = destination(file, config);
    let path = project.join(&target);
    let expected = match file.kind {
        FileKind::Rust | FileKind::Toml => {
            render(registry, file, &SourceEnvironment::from_config(config)?)?.into_bytes()
        }
        FileKind::Asset => registry
            .source(
                &config.expand(
                    file.source
                        .to_str()
                        .context("Registry path must be UTF-8")?,
                )?,
            )?
            .to_vec(),
    };
    let exists = path.exists();
    if matches!(file.target, Target::Theme | Target::ThemeData) && exists {
        // The application owns its palette after init.
    } else if exists {
        let actual =
            fs::read(&path).with_context(|| format!("Read installed {}", path.display()))?;
        ensure!(
            actual == expected,
            "{} already contains local changes; refusing to overwrite it",
            path.display()
        );
    } else {
        plan = plan.stage_bytes(path, expected)?;
    }
    match file.kind {
        FileKind::Rust => wire(plan, project, config, &target),
        FileKind::Asset | FileKind::Toml => Ok(plan),
    }
}

fn install_item(mut plan: Plan, project: &Path, config: &Config, name: &str) -> Result<Plan> {
    let registry = Registry::bundled()?;
    for item in registry.resolve(name)? {
        for file in &item.files {
            plan = install(plan, project, config, &registry, file)?;
        }
    }
    Ok(plan)
}

fn validate_required_theme_tokens(
    project: &Path,
    config: &Config,
    registry: &Registry,
    items: &[&registry::Item],
) -> Result<()> {
    let theme_data = registry
        .items
        .iter()
        .filter(|item| item.name == "theme")
        .flat_map(|item| &item.files)
        .filter(|file| file.target == Target::ThemeData)
        .collect::<Vec<_>>();
    ensure!(
        theme_data.len() == 1,
        "Registry item theme must declare exactly one theme_data file; found {}",
        theme_data.len()
    );
    let path = project.join(destination(theme_data[0], config));
    let source =
        fs::read_to_string(&path).with_context(|| format!("Read theme {}", path.display()))?;
    let document: toml_edit::DocumentMut = source
        .parse()
        .with_context(|| format!("Parse theme {}", path.display()))?;
    let tokens = items
        .iter()
        .flat_map(|item| item.required_theme_tokens.iter())
        .collect::<std::collections::BTreeSet<_>>();
    let mut missing = Vec::new();
    for scheme in ["light", "dark"] {
        let table = document
            .get(scheme)
            .and_then(toml_edit::Item::as_table_like);
        let absent = tokens
            .iter()
            .filter(|token| table.and_then(|table| table.get(token.as_str())).is_none())
            .map(|token| token.as_str())
            .collect::<Vec<_>>();
        if !absent.is_empty() {
            missing.push(format!("table={scheme}: {}", absent.join(", ")));
        }
    }
    ensure!(
        missing.is_empty(),
        "{}: missing required theme tokens (value=<missing>): {}. Add these tokens; existing files were not changed.",
        path.display(),
        missing.join("; ")
    );
    Ok(())
}

fn ignore_metadata(plan: Plan, project: &Path) -> Result<Plan> {
    let path = project.join(".gitignore");
    let mut content = plan.content(&path)?.unwrap_or_default();
    if content
        .lines()
        .any(|line| matches!(line.trim(), ".kinu" | ".kinu/" | "/.kinu" | "/.kinu/"))
    {
        return Ok(plan);
    }
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str("/.kinu/\n");
    plan.stage(path, content)
}

/// Initializes source-owned theme tokens and Kinu dependencies without replacing existing code.
pub fn init(options: InitOptions) -> Result<Vec<PathBuf>> {
    let project = options
        .project
        .canonicalize()
        .with_context(|| format!("Open project {}", options.project.display()))?;
    Transaction::execute(&workspace::locking_root(&project)?, |transaction| {
        let root = match options.root {
            Some(root) => root,
            None => {
                let roots: Vec<_> = ["src/lib.rs", "src/main.rs"]
                    .into_iter()
                    .filter(|name| project.join(name).is_file())
                    .collect();
                ensure!(
                    roots.len() == 1,
                    "Choose --root explicitly: expected one of src/lib.rs or src/main.rs, found {}",
                    roots.len()
                );
                PathBuf::from(roots[0])
            }
        };
        let config = Config {
            version: 2,
            sdk: options.sdk,
            style: options.style,
            base_color: options.base_color,
            root,
            ui: options.ui,
            theme: options.theme,
        };
        validate_config(&config)?;
        config.sdk.validate(&project)?;
        ensure!(
            project.join(&config.root).is_file(),
            "Crate root is missing: {}",
            config.root.display()
        );
        if project.join("kinu.toml").exists() {
            ensure!(
                read_config(&project)? == config,
                "kinu.toml already has a different configuration; edit it explicitly instead of replacing it"
            );
            return transaction.commit(ignore_metadata(Plan::default(), &project)?);
        }

        let manifest = config.manifest_dependencies(&project)?;
        let plan = ignore_metadata(Plan::default(), &project)?
            .stage(project.join("Cargo.toml"), manifest)?
            .stage(project.join("kinu.toml"), toml::to_string_pretty(&config)?)?;
        transaction.commit(install_item(plan, &project, &config, "theme")?)
    })
}

/// Installs editable registry files and their module declarations, preserving a customized theme.
pub fn add(project: &Path, name: &str) -> Result<Vec<PathBuf>> {
    let project = workspace::installation_project(project)?;
    Transaction::execute(&workspace::locking_root(&project)?, |transaction| {
        let config = read_config(&project)?;
        let registry = Registry::bundled()?;
        validate_required_theme_tokens(&project, &config, &registry, &registry.resolve(name)?)?;
        let plan = ignore_metadata(Plan::default(), &project)?;
        transaction.commit(install_item(plan, &project, &config, name)?)
    })
}

/// Reports installed files whose content differs from the bundled registry originals.
pub fn diff(project: &Path, name: &str) -> Result<String> {
    let project = workspace::installation_project(project)?;
    Transaction::execute(&workspace::locking_root(&project)?, |_transaction| {
        let config = read_config(&project)?;
        let registry = Registry::bundled()?;
        let item = registry
            .items
            .iter()
            .find(|item| item.name == name)
            .with_context(|| format!("Unknown registry item {name}"))?;
        let mut output = String::new();
        for file in &item.files {
            let relative = destination(file, &config);
            let path = project.join(&relative);
            if file.kind == FileKind::Asset {
                let actual = fs::read(&path)
                    .with_context(|| format!("Read installed asset {}", path.display()))?;
                let source = config.expand(
                    file.source
                        .to_str()
                        .context("Registry source must be UTF-8")?,
                )?;
                if actual != registry.source(&source)? {
                    output.push_str(&format!("Binary files differ: {}\n", relative.display()));
                }
                continue;
            }
            let installed = fs::read_to_string(&path)
                .with_context(|| format!("Read installed {}", path.display()))?;
            let expected = render(&registry, file, &SourceEnvironment::from_config(&config)?)?;
            if installed != expected {
                output.push_str(&format!(
                    "--- installed/{}\n+++ registry/{}\n",
                    relative.display(),
                    relative.display()
                ));
                let a: Vec<_> = installed.lines().collect();
                let b: Vec<_> = expected.lines().collect();
                let mut lengths = vec![vec![0usize; b.len() + 1]; a.len() + 1];
                for i in (0..a.len()).rev() {
                    for j in (0..b.len()).rev() {
                        lengths[i][j] = if a[i] == b[j] {
                            lengths[i + 1][j + 1] + 1
                        } else {
                            lengths[i + 1][j].max(lengths[i][j + 1])
                        };
                    }
                }
                let (mut i, mut j) = (0, 0);
                while i < a.len() || j < b.len() {
                    if i < a.len() && j < b.len() && a[i] == b[j] {
                        output.push_str(&format!(" {}\n", a[i]));
                        i += 1;
                        j += 1;
                    } else if j < b.len()
                        && (i == a.len() || lengths[i][j + 1] >= lengths[i + 1][j])
                    {
                        output.push_str(&format!("+{}\n", b[j]));
                        j += 1;
                    } else {
                        output.push_str(&format!("-{}\n", a[i]));
                        i += 1;
                    }
                }
            }
        }
        Ok(output)
    })
}
