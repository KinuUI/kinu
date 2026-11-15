use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "cargo kinu", about = "Install editable Kinu components and utilities")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Install an application-owned Rust theme and Kinu dependencies.
    Init {
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// Create or use a shared UI crate at this workspace-relative path.
        #[arg(long)]
        shared_ui: Option<PathBuf>,
        #[arg(long, requires = "shared_ui", default_value = "ui")]
        ui_package: String,
        #[arg(long)]
        kinu_path: Option<PathBuf>,
        #[arg(long, conflicts_with_all = ["kinu_path", "sdk_git", "sdk_rev"])]
        sdk_version: Option<String>,
        #[arg(long, conflicts_with = "kinu_path", requires = "sdk_rev")]
        sdk_git: Option<String>,
        #[arg(long, requires = "sdk_git")]
        sdk_rev: Option<String>,
        #[arg(long, value_enum, default_value = "nova")]
        style: kinu_cli::Style,
        #[arg(long, value_enum)]
        base_color: Option<kinu_cli::BaseColor>,
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long, default_value = "src/ui")]
        ui: PathBuf,
        #[arg(long, default_value = "src/theme.rs")]
        theme: PathBuf,
    },
    /// Copy a component or utility and wire its Rust modules.
    Add {
        name: String,
        /// Replace the requested source; dependency files remain protected.
        #[arg(long)]
        overwrite: bool,
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Show local changes relative to the bundled registry source.
    Diff {
        name: String,
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
}
fn run() -> anyhow::Result<()> {
    let mut args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|arg| arg == "kinu") {
        args.remove(1);
    }
    let files = match Cli::parse_from(args).command {
        Command::Init {
            project,
            shared_ui,
            ui_package,
            kinu_path,
            sdk_version,
            sdk_git,
            sdk_rev,
            style,
            base_color,
            root,
            ui,
            theme,
        } => {
            let canonical_project = project.canonicalize()?;
            let source = match (kinu_path, sdk_git, sdk_rev, sdk_version) {
                (Some(path), None, None, None) => {
                    kinu_cli::SdkSource::local(&canonical_project, &path)?
                }
                (None, Some(url), Some(rev), None) => kinu_cli::SdkSource::Git { url, rev },
                (None, None, None, Some(version)) => kinu_cli::SdkSource::Registry { version },
                _ => anyhow::bail!(
                    "Select the Kinu SDK explicitly with --sdk-version, --kinu-path, or --sdk-git and --sdk-rev"
                ),
            };
            let options = kinu_cli::InitOptions {
                project,
                sdk: source,
                style,
                base_color: base_color.unwrap_or_else(|| style.default_color()),
                root,
                ui,
                theme,
            };
            match shared_ui {
                Some(directory) => kinu_cli::init_shared(options, &directory, &ui_package)?,
                None => kinu_cli::init(options)?,
            }
        }
        Command::Add {
            name,
            project,
            overwrite,
        } => {
            let existing = if overwrite {
                kinu_cli::ExistingSource::Overwrite
            } else {
                kinu_cli::ExistingSource::Preserve
            };
            kinu_cli::add_with_policy(&project, &name, existing)?
        }
        Command::Diff {
            name,
            project,
        } => {
            print!("{}", kinu_cli::diff(&project, &name)?);
            return Ok(());
        }
    };
    for file in files {
        println!("Updated {}", file.display());
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}
