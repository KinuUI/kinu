use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use toml_edit::{DocumentMut, InlineTable, value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum BaseColor {
    Neutral,
    Stone,
    Zinc,
    Mauve,
    Olive,
    Mist,
    Taupe,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum SdkSource {
    Registry { version: String },
    Local { path: PathBuf },
    Git { url: String, rev: String },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    pub sdk: SdkSource,
    pub root: PathBuf,
    pub ui: PathBuf,
    pub theme: PathBuf,
    pub base_color: BaseColor,
}
/// Computes a relocatable path between canonical paths on the same filesystem root.
pub fn relative_to(target: &Path, base: &Path) -> Result<PathBuf> {
    ensure!(
        target.is_absolute() && base.is_absolute(),
        "Relative SDK paths require canonical paths: target={}, base={}",
        target.display(),
        base.display()
    );
    let a: Vec<_> = target.components().collect();
    let b: Vec<_> = base.components().collect();
    ensure!(
        a.first() == b.first(),
        "SDK and project are on different filesystem roots; use --sdk-git and --sdk-rev"
    );
    let shared = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let mut result = PathBuf::new();
    for _ in shared..b.len() {
        result.push("..");
    }
    for part in &a[shared..] {
        result.push(part.as_os_str());
    }
    if result.as_os_str().is_empty() {
        result.push(".");
    }
    Ok(result)
}
impl BaseColor {
    pub fn name(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Stone => "stone",
            Self::Zinc => "zinc",
            Self::Mauve => "mauve",
            Self::Olive => "olive",
            Self::Mist => "mist",
            Self::Taupe => "taupe",
        }
    }
}
impl Config {
    pub fn expand(&self, path: &str) -> Result<PathBuf> {
        expand_source(path, self.base_color)
    }
}
pub fn expand_source(path: &str, base_color: BaseColor) -> Result<PathBuf> {
    let result = path.replace("{base_color}", base_color.name());
    ensure!(
        !result.contains(['{', '}']),
        "Unresolved registry source {path}"
    );
    let result = PathBuf::from(result);
    super::registry::relative(&result)?;
    Ok(result)
}

/// Removes only the retired selector; owned theme and font files are never migrated here.
pub(crate) fn without_legacy_style(source: &str) -> Result<String> {
    let mut document = source.parse::<DocumentMut>().context("Parse kinu.toml for legacy selector migration")?;
    if let Some(style) = document.get("style") {
        ensure!(style.as_str().is_some(), "Legacy kinu.toml style must be a string");
        document.remove("style");
    }
    Ok(document.to_string())
}

impl SdkSource {
    pub fn local(project: &Path, path: &Path) -> Result<Self> {
        let sdk = path
            .canonicalize()
            .with_context(|| format!("Open Kinu SDK {}", path.display()))?;
        let source = Self::Local {
            path: relative_to(&sdk, project)?,
        };
        source.validate(project)?;
        Ok(source)
    }
    pub fn validate(&self, project: &Path) -> Result<()> {
        match self {
            Self::Registry { version } => {
                let parts: Vec<_> = version.split('.').collect();
                ensure!(
                    parts.len() == 3
                        && parts.iter().all(|part| !part.is_empty()
                            && part.bytes().all(|c| c.is_ascii_digit())
                            && (part.len() == 1 || !part.starts_with('0'))),
                    "SDK registry version must be a complete release version, got {version}"
                );
            }
            Self::Local { path } => {
                ensure!(
                    !path.is_absolute() && !path.as_os_str().is_empty(),
                    "Kinu SDK path must be relative to the project: {}",
                    path.display()
                );
                let sdk = project
                    .join(path)
                    .canonicalize()
                    .with_context(|| format!("Open Kinu SDK {}", project.join(path).display()))?;
                for package in ["gpui", "kinu_ui", "gpui_platform"] {
                    ensure!(
                        sdk.join("crates")
                            .join(package)
                            .join("Cargo.toml")
                            .is_file(),
                        "Kinu SDK {} is missing crates/{package}/Cargo.toml",
                        sdk.display()
                    );
                }
            }
            Self::Git { url, rev } => {
                let parsed = url::Url::parse(url)
                    .context("SDK Git URL must be an absolute HTTPS or SSH URL")?;
                ensure!(
                    matches!(parsed.scheme(), "https" | "ssh")
                        && parsed.host_str().is_some()
                        && parsed.password().is_none()
                        && parsed.query().is_none()
                        && parsed.fragment().is_none(),
                    "Unsupported SDK Git URL {url}; use HTTPS or SSH without a password, query or fragment"
                );
                ensure!(
                    rev.len() == 40 && rev.bytes().all(|c| c.is_ascii_hexdigit()),
                    "SDK revision must be a complete 40-character Git commit, got {rev}"
                );
            }
        }
        Ok(())
    }
}
impl Config {
    pub fn read(project: &Path) -> Result<Self> {
        let path = project.join("kinu.toml");
        let source = fs::read_to_string(&path)
            .with_context(|| format!("Read {}; run cargo kinu init first", path.display()))?;
        let header: toml::Value = toml::from_str(&source)?;
        ensure!(
            header.get("version").and_then(toml::Value::as_integer) == Some(2),
            "Unsupported kinu.toml version; version 2 requires explicit SDK source and base_color. Preserve your theme and update the configuration explicitly."
        );
        let config: Self =
            toml::from_str(&without_legacy_style(&source)?).with_context(|| format!("Parse {}", path.display()))?;
        config.sdk.validate(project)?;
        Ok(config)
    }
    pub fn manifest_dependencies(&self, project: &Path) -> Result<String> {
        let path = project.join("Cargo.toml");
        let source =
            fs::read_to_string(&path).with_context(|| format!("Read {}", path.display()))?;
        self.manifest_dependencies_from_source(project, &source)
    }
    pub(crate) fn manifest_dependencies_from_source(
        &self,
        project: &Path,
        source: &str,
    ) -> Result<String> {
        let sdk_manifest = self.sdk_dependencies_from_source(project, source)?;
        let mut manifest = sdk_manifest.parse::<DocumentMut>()?;
        for (name, version, required_features) in [
            ("serde", "1.0.229", &["derive"][..]),
            ("toml", "0.9.8", &[][..]),
        ] {
            let existing = manifest.get("dependencies").and_then(|deps| deps.get(name));
            manifest["dependencies"][name] =
                theme_dependency(existing, name, version, required_features)?;
        }
        Ok(manifest.to_string())
    }
    pub(crate) fn sdk_dependencies_from_source(
        &self,
        project: &Path,
        source: &str,
    ) -> Result<String> {
        let path = project.join("Cargo.toml");
        let mut manifest = source.parse::<DocumentMut>()?;
        ensure!(
            manifest.get("package").is_some(),
            "{} must describe a Rust package",
            path.display()
        );
        if manifest.get("dependencies").is_none() {
            manifest["dependencies"] = toml_edit::Item::Table(toml_edit::Table::new());
        }
        for name in ["gpui", "kinu_ui", "gpui_platform"] {
            let mut dependency = InlineTable::new();
            match &self.sdk {
                SdkSource::Registry { version } => {
                    let package = match name {
                        "gpui" => "kinu-gpui",
                        "gpui_platform" => "kinu-gpui-platform",
                        _ => "kinu_ui",
                    };
                    let requirement = format!("={version}");
                    if let Some(current) = manifest.get("dependencies").and_then(|d| d.get(name)) {
                        let selected_version = current
                            .as_str()
                            .or_else(|| current.get("version").and_then(|v| v.as_str()));
                        let selected_package = current
                            .get("package")
                            .and_then(|v| v.as_str())
                            .unwrap_or(name);
                        ensure!(
                            selected_version == Some(requirement.as_str())
                                && selected_package == package
                                && current.get("path").is_none()
                                && current.get("git").is_none(),
                            "Dependency {name} is not the selected registry package {package}@{requirement}; update it explicitly before init"
                        );
                    }
                    dependency.insert("version", toml_edit::Value::from(requirement));
                    if name != package {
                        dependency.insert("package", toml_edit::Value::from(package));
                    }
                }
                SdkSource::Local { path: sdk } => {
                    let expected = project.join(sdk).join("crates").join(name).canonicalize()?;
                    if let Some(current) = manifest.get("dependencies").and_then(|d| d.get(name)) {
                        let current_path = current.get("path").and_then(|p| p.as_str()).with_context(|| format!("Dependency {name} is not the selected Kinu source; update it explicitly before init"))?;
                        let actual =
                            project.join(current_path).canonicalize().with_context(|| {
                                format!("Open existing dependency {name}: {current_path}")
                            })?;
                        ensure!(
                            actual == expected,
                            "Dependency {name} is not the selected Kinu source {}; update it explicitly before init",
                            expected.display()
                        );
                    }
                    let relative = relative_to(&expected, project)?;
                    dependency.insert(
                        "path",
                        toml_edit::Value::from(
                            relative.to_str().context("SDK path must be UTF-8")?,
                        ),
                    );
                }
                SdkSource::Git { url, rev } => {
                    if let Some(current) = manifest.get("dependencies").and_then(|d| d.get(name)) {
                        ensure!(
                            current.get("git").and_then(|v| v.as_str()) == Some(url)
                                && current.get("rev").and_then(|v| v.as_str()) == Some(rev),
                            "Dependency {name} is not the selected Kinu source {url}@{rev}; update it explicitly before init"
                        );
                    }
                    dependency.insert("git", toml_edit::Value::from(url.as_str()));
                    dependency.insert("rev", toml_edit::Value::from(rev.as_str()));
                }
            }
            if name == "gpui_platform" {
                let mut features = toml_edit::Array::new();
                for feature in ["font-kit", "x11", "wayland"] {
                    features.push(feature);
                }
                if let Some(current) = manifest.get("dependencies").and_then(|d| d.get(name)) {
                    if let Some(old) = current.get("features").and_then(|v| v.as_array()) {
                        for feature in old {
                            let feature = feature
                                .as_str()
                                .context("Dependency features must be strings")?;
                            if !features.iter().any(|v| v.as_str() == Some(feature)) {
                                features.push(feature);
                            }
                        }
                    }
                }
                dependency.insert("features", features.into());
            } else if let Some(current) = manifest.get("dependencies").and_then(|d| d.get(name)) {
                if let Some(features) = current.get("features").and_then(|v| v.as_array()) {
                    dependency.insert("features", features.clone().into());
                }
            }
            if let Some(current) = manifest.get("dependencies").and_then(|d| d.get(name)) {
                for key in ["default-features", "optional", "package"] {
                    if let Some(value) = current.get(key).and_then(|v| v.as_value()) {
                        dependency.insert(key, value.clone());
                    }
                }
            }
            if name == "kinu_ui" && manifest.get("dependencies").and_then(|deps| deps.get(name)).is_none() {
                dependency.insert("default-features", false.into());
            }
            manifest["dependencies"][name] = value(dependency);
        }
        Ok(manifest.to_string())
    }
}

impl Config {
    /// Adds only the resolved registry closure's SDK features. Existing Cargo
    /// sources, default-feature policy, explicit features and comments are retained.
    pub(crate) fn manifest_features_from_source(&self, source: &str, required: &[&str]) -> Result<String> {
        if required.is_empty() { return Ok(source.to_owned()); }
        let mut manifest: DocumentMut = source.parse().context("Parse Cargo.toml to enable component features")?;
        let existing = manifest.get("dependencies").and_then(|deps| deps.get("kinu_ui"))
            .context("Cargo.toml is missing dependencies.kinu_ui; initialize the SDK dependency before adding components")?;
        let dependency = dependency_with_features(existing, "kinu_ui", required)?;
        manifest["dependencies"]["kinu_ui"] = dependency;
        Ok(manifest.to_string())
    }
}

/// Retains an existing Cargo requirement/source and adds only required derive features.
fn theme_dependency(
    existing: Option<&toml_edit::Item>,
    name: &str,
    version: &str,
    required_features: &[&str],
) -> Result<toml_edit::Item> {
    match existing {
        Some(item) => dependency_with_features(item, name, required_features),
        None => dependency_with_features(&value(version), name, required_features),
    }
}

fn dependency_with_features(existing: &toml_edit::Item, name: &str, required_features: &[&str]) -> Result<toml_edit::Item> {
    let mut dependency = existing.clone();
    if let Some(version) = dependency.as_str() {
        let decor = dependency.as_value().expect("Version string is a value").decor().clone();
        let mut table = InlineTable::new();
        table.insert("version", version.into());
        dependency = value(table);
        *dependency.as_value_mut().expect("Inline dependency is a value").decor_mut() = decor;
    }
    let table = dependency.as_table_like_mut().with_context(|| {
        format!("Dependency {name} must be a Cargo version string or dependency table")
    })?;
    if !required_features.is_empty() {
        let mut features = match table.get("features") {
            Some(item) => item
                .as_array()
                .with_context(|| format!("Dependency {name} features must be an array"))?
                .clone(),
            None => toml_edit::Array::new(),
        };
        for feature in features.iter() {
            ensure!(feature.as_str().is_some(), "Dependency {name} features must contain only strings");
        }
        for feature in required_features {
            if !features.iter().any(|item| item.as_str() == Some(*feature)) {
                features.push(*feature);
            }
        }
        table.insert("features", value(features));
    }
    Ok(dependency)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_features_preserve_dependency_sources_comments_and_explicit_policy() {
        let source = "# consumer\n[package]\nname='consumer'\nversion='0.0.0'\n[dependencies]\nkinu_ui = { path = '../sdk', default-features = false, features = ['syntax-rust'] } # owned\n";
        let config = Config { version: 2, sdk: SdkSource::Registry { version: "0.1.0".into() },
            root: "src/lib.rs".into(), ui: "src/ui".into(), theme: "src/theme.rs".into(), base_color: BaseColor::Neutral };
        let updated = config.manifest_features_from_source(source, &["editor", "text-view", "editor"]).unwrap();
        let parsed: DocumentMut = updated.parse().unwrap();
        let dependency = &parsed["dependencies"]["kinu_ui"];
        assert_eq!(dependency["path"].as_str(), Some("../sdk"));
        assert_eq!(dependency["default-features"].as_bool(), Some(false));
        assert_eq!(dependency["features"].as_array().unwrap().iter().map(|value| value.as_str().unwrap()).collect::<Vec<_>>(), vec!["syntax-rust", "editor", "text-view"]);
        assert!(updated.contains("# consumer") && updated.contains("# owned"));
        assert_eq!(config.manifest_features_from_source(&updated, &["editor", "text-view"]).unwrap(), updated);
        let legacy = source.replace(", default-features = false", "");
        let updated = config.manifest_features_from_source(&legacy, &["editor"]).unwrap();
        assert!(!updated.contains("default-features"));
        assert_eq!(config.manifest_features_from_source(source, &[]).unwrap(), source);
    }
    #[test]
    fn generated_theme_dependencies_allow_compatible_updates_and_preserve_existing_requirements() {
        let generated = theme_dependency(None, "serde", "1.0.229", &["derive"]).unwrap();
        assert_eq!(generated["version"].as_str(), Some("1.0.229"));
        assert_eq!(
            generated["features"]
                .as_array()
                .unwrap()
                .get(0)
                .unwrap()
                .as_str(),
            Some("derive")
        );
        let original = value("1");
        let existing = theme_dependency(Some(&original), "serde", "1.0.229", &["derive"]).unwrap();
        assert_eq!(existing["version"].as_str(), Some("1"));
        let generated = theme_dependency(None, "toml", "0.9.8", &[]).unwrap();
        assert_eq!(generated["version"].as_str(), Some("0.9.8"));
    }

    #[test]
    fn sdk_configuration_has_no_compiled_checkout_default() {
        let project = tempfile::tempdir().unwrap();
        let config = Config {
            version: 2,
            sdk: SdkSource::Git {
                url: "https://example.com/team/kinu.git".into(),
                rev: "0123456789abcdef0123456789abcdef01234567".into(),
            },
            root: "src/main.rs".into(),
            ui: "src/ui".into(),
            theme: "src/theme.rs".into(),
            base_color: BaseColor::Taupe,
        };
        config.sdk.validate(project.path()).unwrap();
        fs::write(
            project.path().join("Cargo.toml"),
            "[package]\nname='consumer'\nversion='0.1.0'\n",
        )
        .unwrap();
        let manifest = config.manifest_dependencies(project.path()).unwrap();
        assert!(manifest.contains("gpui_platform"));
        assert!(manifest.contains("rev = \"0123456789abcdef0123456789abcdef01234567\""));
        assert!(!manifest.contains("path ="));
        assert_eq!(config.base_color, BaseColor::Taupe);
        let bad = SdkSource::Git {
            url: "https://example.com/team/kinu.git".into(),
            rev: "main".into(),
        };
        assert!(bad.validate(project.path()).is_err());
    }
    #[test]
    fn local_sdk_paths_are_relocatable() {
        let base = tempfile::tempdir().unwrap().path().canonicalize().unwrap();
        assert_eq!(
            relative_to(&base.join("sdk/crates/gpui"), &base.join("consumer")).unwrap(),
            Path::new("../sdk/crates/gpui")
        );
        assert_eq!(relative_to(&base, &base).unwrap(), Path::new("."));
    }
    #[test]
    fn registry_sdk_generates_matching_packages_without_checkout_paths() {
        let project = tempfile::tempdir().unwrap();
        fs::write(
            project.path().join("Cargo.toml"),
            "[package]\nname='consumer'\nversion='0.1.0'\n",
        )
        .unwrap();
        let config = Config {
            version: 2,
            sdk: SdkSource::Registry {
                version: "0.1.1".into(),
            },
            root: "src/main.rs".into(),
            ui: "src/ui".into(),
            theme: "src/theme.rs".into(),
            base_color: BaseColor::Neutral,
        };
        config.sdk.validate(project.path()).unwrap();
        let generated = config.manifest_dependencies(project.path()).unwrap();
        let manifest = generated.parse::<DocumentMut>().unwrap();
        assert_eq!(
            manifest["dependencies"]["gpui"]["package"].as_str(),
            Some("kinu-gpui")
        );
        assert_eq!(
            manifest["dependencies"]["gpui_platform"]["package"].as_str(),
            Some("kinu-gpui-platform")
        );
        for name in ["gpui", "gpui_platform", "kinu_ui"] {
            assert_eq!(
                manifest["dependencies"][name]["version"].as_str(),
                Some("=0.1.1")
            );
        }
        assert!(!generated.contains("path ="));
        assert!(!generated.contains("git ="));
        fs::write(project.path().join("Cargo.toml"), &generated).unwrap();
        assert!(config.manifest_dependencies(project.path()).is_ok());
        fs::write(
            project.path().join("Cargo.toml"),
            generated.replace("=0.1.1", "=0.1.0"),
        )
        .unwrap();
        assert!(config.manifest_dependencies(project.path()).is_err());
        assert!(
            SdkSource::Registry {
                version: "latest".into()
            }
            .validate(project.path())
            .is_err()
        );
    }
}
