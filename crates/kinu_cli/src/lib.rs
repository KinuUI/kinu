mod config;
pub use config::{BaseColor, Config, SdkSource};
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
    pub base_color: BaseColor,
    pub root: Option<PathBuf>,
    pub ui: PathBuf,
    pub theme: PathBuf,
}
/// Replacing existing source always requires an explicit caller choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExistingSource {
    Preserve,
    Overwrite,
}
fn distribution(name: &str) -> Result<(Registry, String)> {
    let mut registry = Registry::bundled()?;
    let selected = if matches!(name, "theme" | "icon" | "component-foundation" | "component-input-surface" | "component-selection" | "component-table-style") {
        name.to_owned()
    } else {
        registry.project_public_distribution(name)?
    };
    registry.resolve(&selected)?;
    Ok((registry, selected))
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
/// The palette and Rust module names used when emitting editable source.
pub struct SourceEnvironment {
    pub base_color: BaseColor,
    pub theme_module: String,
    pub ui_module: String,
}
impl SourceEnvironment {
    pub fn new(base_color: &str, theme_module: &str, ui_module: &str) -> Result<Self> {
        use clap::ValueEnum;
        let base_color = BaseColor::from_str(base_color, false).map_err(anyhow::Error::msg)?;
        syn::parse_str::<syn::Path>(theme_module).context("Invalid theme module")?;
        syn::parse_str::<syn::Path>(ui_module).context("Invalid UI module")?;
        Ok(Self {
            base_color,
            theme_module: theme_module.into(),
            ui_module: ui_module.into(),
        })
    }
    fn from_config(config: &Config) -> Result<Self> {
        Self::new(
            config.base_color.name(),
            &module_segments(&config.theme, &config.root)?.join("::"),
            &module_segments(&config.ui, &config.root)?.join("::"),
        )
    }
}
/// Emits a registry item's complete Rust files using the same transformation as `add`.
pub fn component_sources(name: &str, environment: &SourceEnvironment) -> Result<Vec<String>> {
    render_sources(name, environment)
}
fn render_sources(
    name: &str,
    environment: &SourceEnvironment,
) -> Result<Vec<String>> {
    let (registry, selected) = distribution(name)?;
    let item = registry
        .items
        .iter()
        .find(|item| item.name == selected)
        .with_context(|| format!("Unknown registry item {name}"))?;
    item.files
        .iter()
        .filter(|file| file.kind == FileKind::Rust)
        .map(|file| render(&registry, file, environment))
        .collect()
}

/// Projects a complete example onto the same public modules as installed components.
pub fn project_example_source(
    source: &str,
    environment: &SourceEnvironment,
) -> Result<String> {
    let registry = Registry::bundled()?;
    registry::project_public_source(
        source,
        &environment.ui_module,
        &registry.public_component_modules()?,
    )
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
            config::expand_source(binding.source(), environment.base_color)?;
        let expression = std::str::from_utf8(registry.source(&path)?)
            .with_context(|| format!("Template expression is not UTF-8: {}", path.display()))?;
        content = registry::apply_binding(&content, binding, expression)?;
    }
    match file.kind {
        FileKind::Rust => {
            if file.target == Target::Ui
                && matches!(file.source.parent(), Some(parent) if parent == Path::new("") || parent == Path::new("utils"))
                && file.destination.parent() != Some(Path::new("components"))
            {
                content = registry::project_public_source(
                    &content,
                    &environment.ui_module,
                    &registry.public_component_modules()?,
                )?;
            }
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
    existing: ExistingSource,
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
        if actual != expected {
            if file.source == Path::new("utils/presentation.rs") && existing == ExistingSource::Preserve {
                let actual = std::str::from_utf8(&actual).context("Read installed Flow theme reader")?;
                registry::validate_theme_color_owner(actual).with_context(|| format!("Validate installed theme reader {}", path.display()))?;
            }
            if file.source == Path::new("utils/presentation.rs") && existing == ExistingSource::Preserve {
                use quote::ToTokens;
                let actual = syn::parse_file(std::str::from_utf8(&actual)?)?;
                let expected = syn::parse_file(std::str::from_utf8(&expected)?)?;
                if actual.to_token_stream().to_string() == expected.to_token_stream().to_string() {
                    return wire(plan, project, config, &target);
                }
            }
            ensure!(
                existing == ExistingSource::Overwrite,
                "{} already contains local changes; refusing to overwrite it without --overwrite",
                path.display()
            );
            plan = plan.stage_bytes(path.clone(), expected)?;
        }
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
            plan = install(
                plan,
                project,
                config,
                &registry,
                file,
                ExistingSource::Preserve,
            )?;
        }
    }
    Ok(plan)
}

fn theme_file(registry: &Registry, target: Target) -> Result<&RegistryFile> {
    let files = registry
        .items
        .iter()
        .filter(|item| item.name == "theme")
        .flat_map(|item| &item.files)
        .filter(|file| file.target == target)
        .collect::<Vec<_>>();
    let label = match target {
        Target::Theme => "theme",
        Target::ThemeData => "theme_data",
        _ => anyhow::bail!("Unsupported theme schema target {target:?}"),
    };
    ensure!(
        files.len() == 1,
        "Registry item theme must declare exactly one {label} file; found {}",
        files.len()
    );
    Ok(files[0])
}

fn merge_missing_settings(
    existing: &mut dyn toml_edit::TableLike,
    template: &dyn toml_edit::TableLike,
    path: &str,
) -> Result<()> {
    for (key, value) in template.iter() {
        let field = format!("{path}.{key}");
        match existing.get_mut(key) {
            None => {
                existing.insert(key, value.clone());
            }
            Some(current) => {
                if let Some(table) = value.as_table_like() {
                    let current = current.as_table_like_mut().with_context(|| {
                        format!(
                            "{field}: expected a settings table; existing value was not replaced"
                        )
                    })?;
                    merge_missing_settings(current, table, &field)?;
                }
            }
        }
    }
    Ok(())
}

/// Moves the legacy brand role without choosing between conflicting user colors.
fn migrate_brand_colors(
    data: toml_edit::DocumentMut,
    template: &toml_edit::DocumentMut,
) -> Result<toml_edit::DocumentMut> {
    let mut migrated = data;
    for scheme in ["light", "dark"] {
        let legacy = migrated.get("flow")
            .and_then(|item| item.get(scheme))
            .and_then(|item| item.get("fluid-accent"))
            .cloned();
        let current = migrated.get(scheme)
            .and_then(|item| item.get("brand"));
        if let (Some(current), Some(legacy)) = (current, legacy.as_ref()) {
            ensure!(
                current.as_str().is_some() && current.as_str() == legacy.as_str(),
                "{scheme}.brand conflicts with flow.{scheme}.fluid-accent; consolidate the two brand values before installing components; no application files changed"
            );
        }
        if current.is_none() {
            let value = match legacy {
                Some(value) => value,
                None => template.get(scheme)
                    .and_then(|item| item.get("brand"))
                    .with_context(|| format!("Registry theme is missing {scheme}.brand"))?
                    .clone(),
            };
            let table = migrated.get_mut(scheme)
                .and_then(toml_edit::Item::as_table_like_mut)
                .with_context(|| format!("{scheme}: expected a theme table; no application files changed"))?;
            table.insert("brand", value);
        }
        if let Some(table) = migrated.get_mut("flow")
            .and_then(|item| item.get_mut(scheme))
            .and_then(toml_edit::Item::as_table_like_mut) {
            table.remove("fluid-accent");
        }
    }
    Ok(migrated)
}

fn theme_setting_value(item: &toml_edit::Item) -> Result<toml::Value> {
    let mut document = toml_edit::DocumentMut::new();
    document["value"] = item.clone();
    let mut parsed: toml::Table = toml::from_str(&document.to_string())
        .context("Decode authored theme setting for conflict comparison")?;
    parsed.remove("value").context("Missing authored theme setting")
}

/// Extracts only the neutral RGB form used by the previous bundled recipes.
fn legacy_overlay_opacity(value: &toml_edit::Item, scheme: &str, state: &str) -> Result<f64> {
    let invalid = || format!("{scheme}.{state}: legacy state color cannot be represented by the shared overlay; set {state}-opacity and remove the old color explicitly; no files changed");
    let text = value.as_str().with_context(invalid)?.trim().to_ascii_lowercase();
    let inner = text.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')).with_context(invalid)?;
    let (channels, alpha) = inner.split_once('/').with_context(invalid)?;
    let channels = channels.split_whitespace().map(str::parse::<f64>).collect::<std::result::Result<Vec<_>, _>>().with_context(invalid)?;
    let neutral = if scheme == "light" { 0.0 } else { 255.0 };
    ensure!(channels.len() == 3 && channels.iter().all(|c| *c == neutral), "{}", invalid());
    let alpha = alpha.trim();
    let opacity = match alpha.strip_suffix('%') {
        Some(percent) => percent.trim().parse::<f64>().with_context(invalid)? / 100.0,
        None => alpha.parse::<f64>().with_context(invalid)?,
    };
    ensure!(opacity.is_finite() && (0.0..=1.0).contains(&opacity), "{}", invalid());
    Ok(opacity)
}

fn migrate_overlay_recipes(
    data: toml_edit::DocumentMut,
    template: &toml_edit::DocumentMut,
) -> Result<toml_edit::DocumentMut> {
    let mut migrated = data;
    for scheme in ["light", "dark"] {
        for state in ["hover", "active", "tint", "tint-hover"] {
            let key = format!("{state}-opacity");
            let mut authored = Vec::new();
            if let Some(value) = migrated.get(scheme).and_then(|t| t.get(&key)) {
                let value = theme_setting_value(value)?;
                let opacity = value.as_float().or_else(|| value.as_integer().map(|n| n as f64))
                    .with_context(|| format!("{scheme}.{key}: expected an opacity; no files changed"))?;
                ensure!(opacity.is_finite() && (0.0..=1.0).contains(&opacity), "{scheme}.{key}: opacity must be between 0 and 1; no files changed");
                authored.push(opacity);
            }
            for value in [
                migrated.get(scheme).and_then(|t| t.get(state)),
                migrated.get("flow").and_then(|t| t.get(scheme)).and_then(|t| t.get(state)),
            ].into_iter().flatten() {
                authored.push(legacy_overlay_opacity(value, scheme, state)?);
            }
            ensure!(authored.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 1e-9),
                "{scheme}.{key}: conflicting legacy state colors or opacity; consolidate the values; no files changed");
            let value = match authored.first() {
                Some(opacity) => toml_edit::value(*opacity),
                None => template.get(scheme).and_then(|t| t.get(&key)).with_context(|| format!("Registry theme missing {scheme}.{key}"))?.clone(),
            };
            let table = migrated.get_mut(scheme).and_then(toml_edit::Item::as_table_like_mut)
                .with_context(|| format!("{scheme}: expected a theme table; no files changed"))?;
            if table.get(&key).is_none() { table.insert(&key, value); }
            table.remove(state);
            if let Some(table) = migrated.get_mut("flow").and_then(|t| t.get_mut(scheme)).and_then(toml_edit::Item::as_table_like_mut) {
                table.remove(state);
            }
        }
    }
    Ok(migrated)
}

fn migrate_scheme_colors(
    data: toml_edit::DocumentMut,
    template: &toml_edit::DocumentMut,
) -> Result<toml_edit::DocumentMut> {
    let mut migrated = data;
    let keys = ["checker-a", "checker-b", "overlay",
        "destructive-light", "destructive-fill", "destructive-foreground", "radio-border",
        "selected", "thumb", "info", "success", "warning", "surfaces", "shadows"];
    for scheme in ["light", "dark"] {
        let expected = template.get(scheme).and_then(toml_edit::Item::as_table_like)
            .with_context(|| format!("Registry theme is missing {scheme}"))?;
        let legacy = migrated.get("flow").and_then(|item| item.get(scheme)).cloned();
        if let Some(legacy) = &legacy {
            let table = legacy.as_table_like().with_context(|| format!("flow.{scheme}: expected a color table; no files changed"))?;
            for (key, _) in table.iter() {
                ensure!(keys.contains(&key), "Unknown legacy color flow.{scheme}.{key}; no files changed");
            }
        }
        let target = migrated.get_mut(scheme).and_then(toml_edit::Item::as_table_like_mut)
            .with_context(|| format!("{scheme}: expected a color table; no files changed"))?;
        for key in keys {
            let value = expected.get(key).with_context(|| format!("Registry theme is missing {scheme}.{key}"))?;
            let old = legacy.as_ref().and_then(|item| item.get(key));
            if let Some(current) = target.get(key) {
                if let Some(old) = old {
                    ensure!(theme_setting_value(current)? == theme_setting_value(old)?,
                        "{scheme}.{key} conflicts with flow.{scheme}.{key}; consolidate the two values; no files changed");
                }
            } else {
                let value = match old { Some(old) => old, None => value };
                target.insert(key, value.clone());
            }
        }
        if let Some(flow) = migrated.get_mut("flow").and_then(toml_edit::Item::as_table_like_mut) {
            flow.remove(scheme);
        }
    }
    Ok(migrated)
}

enum ThemeExtension {
    ThemeOnly,
    Components,
}

/// Moves the former implementation-specific section without replacing authored values.
fn migrate_component_settings(mut data: toml_edit::DocumentMut) -> Result<toml_edit::DocumentMut> {
    if let Some(legacy) = data.remove("flow") {
        ensure!(legacy.is_table(), "flow: expected a settings table; no files changed");
        ensure!(data.get("components").is_none(), "Both flow and components settings exist; consolidate them explicitly before installing components; no files changed");
        data["components"] = legacy;
    }
    Ok(data)
}

/// Keeps named animation values while removing the implementation-specific section name.
fn migrate_animation_profiles(mut data: toml_edit::DocumentMut) -> Result<toml_edit::DocumentMut> {
    if let Some(motion) = data.get_mut("motion").and_then(toml_edit::Item::as_table_like_mut) {
        if let Some(legacy) = motion.remove("standard") {
            ensure!(legacy.is_table(), "motion.standard: expected animation profiles; no files changed");
            ensure!(motion.get("animations").is_none(), "Both motion.standard and motion.animations exist; consolidate them explicitly before installing components; no files changed");
            motion.insert("animations", legacy);
        }
    }
    Ok(data)
}

/// Installs only missing shared settings and upgrades the loader in the same transaction.
fn prepare_theme(
    mut plan: Plan,
    project: &Path,
    config: &Config,
    registry: &Registry,
    extension: ThemeExtension,
) -> Result<Plan> {
    let data_file = theme_file(registry, Target::ThemeData)?;
    let data_path = project.join(destination(data_file, config));
    let environment = SourceEnvironment::from_config(config)?;
    let template = render(registry, data_file, &environment)?.parse::<toml_edit::DocumentMut>()?;
    let original = fs::read_to_string(&data_path)
        .with_context(|| format!("Read application theme {}", data_path.display()))?;
    let mut data = original
        .parse::<toml_edit::DocumentMut>()
        .with_context(|| format!("Parse application theme {}", data_path.display()))?;
    data = migrate_brand_colors(data, &template)?;
    data = migrate_overlay_recipes(data, &template)?;
    data = migrate_scheme_colors(data, &template)?;
    for scheme in ["light", "dark"] {
        let path = format!("{scheme}.syntax");
        let expected = template.get(scheme).and_then(|table| table.get("syntax"))
            .with_context(|| format!("Registry theme is missing {path}"))?;
        let target = data.get_mut(scheme).and_then(toml_edit::Item::as_table_like_mut)
            .with_context(|| format!("{}: {scheme} must be a theme table; no files changed", data_path.display()))?;
        match target.get_mut("syntax") {
            None => { target.insert("syntax", expected.clone()); }
            Some(current) => {
                let expected = expected.as_table_like().with_context(|| format!("Registry {path} must be a table"))?;
                let current = current.as_table_like_mut()
                    .with_context(|| format!("{}: {path} must be a table; existing value was not replaced", data_path.display()))?;
                for (key, value) in current.iter() {
                    ensure!(expected.get(key).is_some(), "{}: unknown token {path}.{key}; no files changed", data_path.display());
                    ensure!(value.as_str().is_some(), "{}: {path}.{key} must be a color string; existing value was not replaced", data_path.display());
                }
                merge_missing_settings(current, expected, &path)?;
            }
        }
    }
    data = migrate_component_settings(data)?;
    data = migrate_animation_profiles(data)?;
    if let Some(components) = data.get("components").and_then(toml_edit::Item::as_table_like) {
        ensure!(
            components.get("transitions").is_none() && components.get("easings").is_none(),
            "{}: the previous components.transitions/components.easings motion API requires updating theme.rs, theme.toml, and copied component sources together; no files changed",
            data_path.display()
        );
    }
    let sections: &[&str] = match extension {
        ThemeExtension::ThemeOnly => &["motion"],
        ThemeExtension::Components => &["motion", "components"],
    };
    for &section in sections {
        let expected = template
            .get(section)
            .with_context(|| format!("Registry theme is missing {section}"))?;
        match data.get_mut(section) {
            None => {
                data[section] = expected.clone();
            }
            Some(current) => {
                let expected = expected
                    .as_table_like()
                    .with_context(|| format!("Registry {section} must be a table"))?;
                let current = current.as_table_like_mut().with_context(|| {
                    format!(
                        "{}: {section} must be a table; no files changed",
                        data_path.display()
                    )
                })?;
                merge_missing_settings(current, expected, section).with_context(|| {
                    format!("Merge missing settings in {}", data_path.display())
                })?;
            }
        }
    }
    let schema = theme_file(registry, Target::Theme)?;
    let schema_path = project.join(destination(schema, config));
    let installed = fs::read_to_string(&schema_path)
        .with_context(|| format!("Read application theme loader {}", schema_path.display()))?;
    let template = render(registry, schema, &environment)?;
    let upgraded = registry::upgrade_theme_source(&installed, &template).with_context(|| {
        format!(
            "Upgrade theme loader {}; no application files changed",
            schema_path.display()
        )
    })?;
    if data.to_string() != original {
        plan = plan.stage(data_path, data.to_string())?;
    }
    if upgraded != installed {
        plan = plan.stage(schema_path, upgraded)?;
    }
    if let Some(file) = registry.items.iter().flat_map(|item| &item.files)
        .find(|file| file.source == Path::new("utils/presentation.rs")) {
        let path = project.join(destination(file, config));
        if let Some(installed) = plan.content(&path)? {
            registry::validate_theme_color_owner(&installed).with_context(|| format!("Validate installed theme reader {}", path.display()))?;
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
    let path = project.join(destination(
        theme_file(registry, Target::ThemeData)?,
        config,
    ));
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
    add_with_policy(project, name, ExistingSource::Preserve)
}

/// Installs the component with an explicit replacement policy; dependency files remain protected.
pub fn add_with_policy(project: &Path, name: &str, existing: ExistingSource) -> Result<Vec<PathBuf>> {
    install_source(project, name, existing)
}

fn install_source(
    project: &Path,
    name: &str,
    existing: ExistingSource,
) -> Result<Vec<PathBuf>> {
    let project = workspace::installation_project(project)?;
    Transaction::execute(&workspace::locking_root(&project)?, |transaction| {
        let config = read_config(&project)?;
        let (registry, selected) = distribution(name)?;
        let items = registry.resolve(&selected)?;
        validate_required_theme_tokens(&project, &config, &registry, &items)?;
        let mut plan = ignore_metadata(Plan::default(), &project)?;
        let features = items.iter().flat_map(|item| item.kinu_ui_features.iter().map(String::as_str))
            .collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        let manifest_path = project.join("Cargo.toml");
        let source = plan.content(&manifest_path)?.context("Installation project is missing Cargo.toml")?;
        let manifest = config.manifest_features_from_source(&source, &features)?;
        if manifest != source { plan = plan.stage(manifest_path, manifest)?; }
        let config_path = project.join("kinu.toml");
        let original = fs::read_to_string(&config_path)?;
        let normalized = config::without_legacy_style(&original)?;
        if normalized != original { plan = plan.stage(config_path, normalized)?; }

        let extension = if items.iter().any(|item| item.name.starts_with("component-")) {
            ThemeExtension::Components
        } else {
            ThemeExtension::ThemeOnly
        };
        if items.iter().any(|item| !item.files.is_empty()) && (!selected.starts_with("utility-") || items.iter().any(|item| item.name == "theme" || item.name.starts_with("component-"))) {
            plan = prepare_theme(plan, &project, &config, &registry, extension)?;
        }
        for item in items {
            let policy = if item.name == selected {
                existing
            } else {
                ExistingSource::Preserve
            };
            for file in &item.files {
                plan = install(plan, &project, &config, &registry, file, policy)?;
            }
        }
        transaction.commit(plan)
    })
}

/// Reports installed files whose content differs from the bundled registry originals.
pub fn diff(project: &Path, name: &str) -> Result<String> {
    compare_source(project, name)
}

fn compare_source(project: &Path, name: &str) -> Result<String> {
    let project = workspace::installation_project(project)?;
    Transaction::execute(&workspace::locking_root(&project)?, |_transaction| {
        let config = read_config(&project)?;
        let (registry, selected) = distribution(name)?;
        let item = registry
            .items
            .iter()
            .find(|item| item.name == selected)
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
