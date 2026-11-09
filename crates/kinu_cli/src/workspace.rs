use crate::{Config, InitOptions, Plan, Transaction, config::relative_to};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use toml_edit::{DocumentMut, InlineTable, value};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ApplicationConfig {
    version: u32,
    shared_ui: SharedUi,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SharedUi {
    path: PathBuf,
}

fn workspace_root(project: &Path) -> Result<Option<PathBuf>> {
    for directory in project.ancestors() {
        let path = directory.join("Cargo.toml");
        if !path.exists() {
            continue;
        }
        let manifest = fs::read_to_string(&path)?
            .parse::<DocumentMut>()
            .with_context(|| format!("Parse {}", path.display()))?;
        if manifest.get("workspace").is_some() {
            return Ok(Some(directory.to_owned()));
        }
    }
    Ok(None)
}
pub(crate) fn locking_root(project: &Path) -> Result<PathBuf> {
    Ok(workspace_root(project)?.unwrap_or_else(|| project.to_owned()))
}

/// Resolves an application's explicit shared UI target without following routing chains.
pub(crate) fn installation_project(project: &Path) -> Result<PathBuf> {
    let project = project.canonicalize()?;
    let path = project.join("kinu.toml");
    let source = fs::read_to_string(&path)
        .with_context(|| format!("Read {}; run cargo kinu init first", path.display()))?;
    let document: toml::Value = toml::from_str(&source)?;
    if document.get("shared_ui").is_none() {
        return Ok(project);
    }
    let config: ApplicationConfig = toml::from_str(&source)?;
    ensure!(
        config.version == 1,
        "Unsupported shared UI routing version in {}",
        path.display()
    );
    ensure!(
        !config.shared_ui.path.is_absolute(),
        "Shared UI target must be relative to the application in {}",
        path.display()
    );
    let target = project
        .join(&config.shared_ui.path)
        .canonicalize()
        .with_context(|| format!("Open shared UI target {}", config.shared_ui.path.display()))?;
    let root = workspace_root(&project)?.context("Shared UI routing requires a Cargo workspace")?;
    ensure!(
        target.starts_with(&root) && target != project,
        "Shared UI target must be a different crate within {}",
        root.display()
    );
    ensure!(
        workspace_root(&target)?.as_ref() == Some(&root),
        "Shared UI target belongs to a different workspace"
    );
    Config::read(&target)?;
    Ok(target)
}

/// Creates an application-owned UI library and connects it to a Cargo workspace in one transaction.
pub fn init_shared(options: InitOptions, directory: &Path, package: &str) -> Result<Vec<PathBuf>> {
    crate::validate_relative(directory)?;
    ensure!(
        package
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            && package
                .bytes()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase()),
        "UI package must use snake_case: {package}"
    );
    syn::parse_str::<syn::Ident>(package).context("UI package must be a valid Rust identifier")?;
    ensure!(
        !["gpui", "gpui_platform", "kinu_ui", "serde", "toml"].contains(&package),
        "UI package name conflicts with a required SDK dependency: {package}"
    );
    let app = options.project.canonicalize()?;
    options.sdk.validate(&app)?;
    let root = locking_root(&app)?;
    let shared = root.join(directory);
    ensure!(
        shared != app && !app.starts_with(&shared),
        "Shared UI crate must be separate from the application"
    );
    let local_sdk = match &options.sdk {
        crate::SdkSource::Local { path } => Some(app.join(path).canonicalize()?),
        _ => None,
    };
    let config = Config {
        version: 2,
        sdk: options.sdk,
        style: options.style,
        base_color: options.base_color,
        root: options.root.unwrap_or_else(|| "src/lib.rs".into()),
        ui: options.ui,
        theme: options.theme,
    };
    // Local SDK paths were resolved relative to the invoking application.
    let config = match config.sdk {
        crate::SdkSource::Local { ref path } => {
            let sdk = app.join(path).canonicalize()?;
            Config {
                sdk: crate::SdkSource::Local {
                    path: relative_to(&sdk, &shared)?,
                },
                ..config
            }
        }
        _ => config,
    };
    crate::validate_config(&config)?;
    ensure!(
        config.root == Path::new("src/lib.rs"),
        "Shared UI crate root must be src/lib.rs"
    );
    Transaction::execute(&root, |transaction| {
        let route = toml::to_string_pretty(&ApplicationConfig {
            version: 1,
            shared_ui: SharedUi {
                path: relative_to(&shared, &app)?,
            },
        })?;
        let route_path = app.join("kinu.toml");
        if route_path.exists() {
            let existing: ApplicationConfig = toml::from_str(&fs::read_to_string(&route_path)?)
                .context("Application already has standalone Kinu configuration; move its owned UI files and configuration to the shared crate before switching")?;
            ensure!(
                existing.version == 1 && existing.shared_ui.path == relative_to(&shared, &app)?,
                "Application already targets a different shared UI crate"
            );
        }
        let manifest_path = shared.join("Cargo.toml");
        let source = if manifest_path.exists() {
            fs::read_to_string(&manifest_path)?
        } else {
            format!(
                "[package]\nname = {package:?}\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n\n[dependencies]\n"
            )
        };
        let ui_manifest = source.parse::<DocumentMut>()?;
        ensure!(
            ui_manifest["package"]["name"].as_str() == Some(package),
            "Shared UI package name differs from {package}"
        );
        ensure!(
            ui_manifest.get("workspace").is_none(),
            "Shared UI crate cannot declare a nested workspace"
        );
        if shared.join("kinu.toml").exists() {
            ensure!(
                Config::read(&shared)? == config,
                "Shared UI crate has a different Kinu configuration"
            );
        } else {
            ensure!(
                !shared.join("src/lib.rs").exists(),
                "Existing UI crate must be initialized explicitly before connecting it"
            );
        }
        let generated = if let Some(sdk) = local_sdk.as_ref().filter(|_| !manifest_path.exists()) {
            let app_config = Config {
                sdk: crate::SdkSource::local(&app, sdk)?,
                ..config.clone()
            };
            let mut manifest = app_config
                .manifest_dependencies_from_source(&app, &source)?
                .parse::<DocumentMut>()?;
            for name in ["gpui", "gpui_platform", "kinu_ui"] {
                let target = sdk.join("crates").join(name).canonicalize()?;
                manifest["dependencies"][name]["path"] = value(
                    relative_to(&target, &shared)?
                        .to_str()
                        .context("SDK path must be UTF-8")?,
                );
            }
            manifest.to_string()
        } else {
            config.manifest_dependencies_from_source(&shared, &source)?
        };
        let workspace_path = root.join("Cargo.toml");
        let mut workspace = fs::read_to_string(&workspace_path)?.parse::<DocumentMut>()?;
        if workspace.get("workspace").is_none() {
            workspace["workspace"] = toml_edit::Item::Table(toml_edit::Table::new());
            workspace["workspace"]["resolver"] = value("2");
        }
        if workspace["workspace"].get("members").is_none() {
            workspace["workspace"]["members"] = value(toml_edit::Array::new());
        }
        let members = workspace["workspace"]["members"]
            .as_array_mut()
            .context("workspace.members must be an array")?;
        let relative = directory.to_str().context("UI directory must be UTF-8")?;
        if !members.iter().any(|v| v.as_str() == Some(relative)) {
            members.push(relative);
        }
        if app != root {
            let app_member = relative_to(&app, &root)?;
            let member = app_member
                .to_str()
                .context("Application directory must be UTF-8")?;
            if !members.iter().any(|v| v.as_str() == Some(member)) {
                members.push(member);
            }
        }
        let app_manifest_path = app.join("Cargo.toml");
        let app_source = if app_manifest_path == workspace_path {
            workspace.to_string()
        } else {
            fs::read_to_string(&app_manifest_path)?
        };
        let app_sdk = match &config.sdk {
            crate::SdkSource::Local { .. } => crate::SdkSource::Local {
                path: relative_to(
                    local_sdk.as_ref().context("Missing resolved local SDK")?,
                    &app,
                )?,
            },
            other => other.clone(),
        };
        let app_config = Config {
            sdk: app_sdk,
            ..config.clone()
        };
        let mut app_manifest = app_config
            .sdk_dependencies_from_source(&app, &app_source)?
            .parse::<DocumentMut>()?;
        let dependency_path = relative_to(&shared, &app)?;
        if let Some(existing) = app_manifest["dependencies"].get(package) {
            ensure!(
                existing.get("path").and_then(|p| p.as_str()) == dependency_path.to_str(),
                "Dependency {package} already points to another package"
            );
        }
        let mut dependency = InlineTable::new();
        if let Some(existing) = app_manifest["dependencies"].get(package) {
            ensure!(
                existing
                    .get("package")
                    .and_then(|p| p.as_str())
                    .is_none_or(|name| name == package),
                "Dependency {package} aliases another package"
            );
            let table = existing
                .as_table_like()
                .context("Shared UI dependency must be a table")?;
            for (key, item) in table.iter() {
                dependency.insert(
                    key,
                    item.as_value()
                        .with_context(|| format!("Unsupported shared UI dependency field {key}"))?
                        .clone(),
                );
            }
        }
        dependency.insert(
            "path",
            dependency_path
                .to_str()
                .context("UI dependency path must be UTF-8")?
                .into(),
        );
        app_manifest["dependencies"][package] = value(dependency);
        let mut plan = Plan::default()
            .stage(workspace_path, workspace.to_string())?
            .stage(app_manifest_path, app_manifest.to_string())?
            .stage(manifest_path, generated)?
            .stage(shared.join("kinu.toml"), toml::to_string_pretty(&config)?)?
            .stage(route_path, route)?;
        if !shared.join("src/lib.rs").exists() {
            let module = crate::module_segments(&config.ui, &config.root)?.join("::");
            plan = plan.stage(shared.join("src/lib.rs"), format!("pub use {module}::*;\n"))?;
        }
        plan = crate::ignore_metadata(plan, &root)?;
        plan = crate::ignore_metadata(plan, &shared)?;
        transaction.commit(crate::install_item(plan, &shared, &config, "theme")?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn application(root: &Path, directory: &str) -> PathBuf {
        let app = root.join(directory);
        fs::create_dir_all(app.join("src")).unwrap();
        fs::write(
            app.join("Cargo.toml"),
            "[package]\nname='desktop'\nversion='0.1.0'\nedition='2024'\n",
        )
        .unwrap();
        fs::write(app.join("src/main.rs"), "fn main() {}\n").unwrap();
        app
    }
    fn options(app: &Path) -> InitOptions {
        InitOptions {
            project: app.into(),
            sdk: crate::SdkSource::Registry {
                version: "0.1.1".into(),
            },
            style: crate::Style::Nova,
            base_color: crate::BaseColor::Neutral,
            root: None,
            ui: "src/ui".into(),
            theme: "src/theme.rs".into(),
        }
    }
    #[test]
    fn workspace_routes_components_and_preserves_customized_theme() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            "[workspace]\nmembers=['apps/desktop']\nresolver='2'\n",
        )
        .unwrap();
        let app = application(temp.path(), "apps/desktop");
        init_shared(options(&app), Path::new("crates/ui"), "ui").unwrap();
        let target = temp.path().join("crates/ui").canonicalize().unwrap();
        assert_eq!(installation_project(&app).unwrap(), target);
        crate::add(&app, "button").unwrap();
        assert!(target.join("src/ui/button.rs").is_file());
        assert!(!app.join("src/ui").exists());
        assert!(crate::diff(&app, "button").unwrap().is_empty());
        let theme = target.join("src/theme.toml");
        let customized = format!(
            "{}\n# Application-owned theme\n",
            fs::read_to_string(&theme).unwrap()
        );
        fs::write(&theme, &customized).unwrap();
        assert!(
            init_shared(options(&app), Path::new("crates/ui"), "ui")
                .unwrap()
                .is_empty()
        );
        assert_eq!(fs::read_to_string(theme).unwrap(), customized);
        let manifest: toml::Value =
            toml::from_str(&fs::read_to_string(app.join("Cargo.toml")).unwrap()).unwrap();
        assert_eq!(
            manifest["dependencies"]["ui"]["path"].as_str(),
            Some("../../crates/ui")
        );
        assert!(
            fs::read_to_string(target.join("src/lib.rs"))
                .unwrap()
                .contains("pub mod theme;")
        );
    }
    #[test]
    fn package_root_becomes_a_workspace_without_replacing_application_code() {
        let temp = tempfile::tempdir().unwrap();
        let app = application(temp.path(), ".");
        let original = fs::read(app.join("src/main.rs")).unwrap();
        init_shared(options(&app), Path::new("crates/ui"), "ui").unwrap();
        assert_eq!(fs::read(app.join("src/main.rs")).unwrap(), original);
        let manifest: toml::Value =
            toml::from_str(&fs::read_to_string(app.join("Cargo.toml")).unwrap()).unwrap();
        assert_eq!(
            manifest["workspace"]["members"][0].as_str(),
            Some("crates/ui")
        );
        assert_eq!(
            manifest["dependencies"]["ui"]["path"].as_str(),
            Some("crates/ui")
        );
    }
    #[test]
    fn invalid_targets_and_dependency_conflicts_fail_before_writing() {
        let temp = tempfile::tempdir().unwrap();
        let app = application(temp.path(), ".");
        let before = fs::read(app.join("Cargo.toml")).unwrap();
        assert!(init_shared(options(&app), Path::new("../outside"), "ui").is_err());
        assert!(init_shared(options(&app), Path::new("crates/ui"), "invalid-name").is_err());
        assert_eq!(fs::read(app.join("Cargo.toml")).unwrap(), before);
        fs::write(
            app.join("Cargo.toml"),
            format!(
                "{}\n[dependencies]\nui='1'\n",
                String::from_utf8(before).unwrap()
            ),
        )
        .unwrap();
        let before = fs::read(app.join("Cargo.toml")).unwrap();
        assert!(init_shared(options(&app), Path::new("crates/ui"), "ui").is_err());
        assert_eq!(fs::read(app.join("Cargo.toml")).unwrap(), before);
        assert!(!app.join("crates/ui/Cargo.toml").exists());
        assert!(!app.join("kinu.toml").exists());
    }
    #[test]
    fn routes_cannot_escape_the_workspace_or_chain_to_another_route() {
        let temp = tempfile::tempdir().unwrap();
        let app = application(temp.path(), ".");
        init_shared(options(&app), Path::new("crates/ui"), "ui").unwrap();
        let outside = tempfile::tempdir().unwrap();
        let path = relative_to(
            &outside.path().canonicalize().unwrap(),
            &app.canonicalize().unwrap(),
        )
        .unwrap();
        fs::write(
            app.join("kinu.toml"),
            toml::to_string(&ApplicationConfig {
                version: 1,
                shared_ui: SharedUi { path },
            })
            .unwrap(),
        )
        .unwrap();
        assert!(installation_project(&app).is_err());
        fs::write(
            app.join("kinu.toml"),
            "version=1\n[shared_ui]\npath='crates/ui'\n",
        )
        .unwrap();
        fs::write(
            app.join("crates/ui/kinu.toml"),
            "version=1\n[shared_ui]\npath='../other'\n",
        )
        .unwrap();
        assert!(installation_project(&app).is_err());
    }
    #[test]
    fn local_sdk_is_rebased_for_a_new_shared_crate() {
        let temp = tempfile::tempdir().unwrap();
        let app = application(temp.path(), ".");
        let sdk = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let mut selected = options(&app);
        selected.sdk = crate::SdkSource::local(&app.canonicalize().unwrap(), &sdk).unwrap();
        init_shared(selected, Path::new("crates/ui"), "ui").unwrap();
        let target = app.join("crates/ui");
        let config = Config::read(&target).unwrap();
        match config.sdk {
            crate::SdkSource::Local { path } => {
                assert_eq!(target.join(path).canonicalize().unwrap(), sdk)
            }
            _ => panic!("Expected local SDK"),
        }
        crate::add(&app, "button").unwrap();
        let library = fs::read_to_string(target.join("src/lib.rs")).unwrap();
        syn::parse_file(&library).unwrap();
        assert!(library.contains("pub use ui::*;"));
    }
}
