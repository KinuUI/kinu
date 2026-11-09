use anyhow::{Context, Result, anyhow, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Write,
    path::{Component, Path, PathBuf},
};

struct Change {
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct Plan {
    changes: BTreeMap<PathBuf, Change>,
}
impl Plan {
    fn bytes(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        match self.changes.get(path) {
            Some(change) => Ok(Some(change.after.clone())),
            None => read_optional(path),
        }
    }
    pub(crate) fn content(&self, path: &Path) -> Result<Option<String>> {
        self.bytes(path)?
            .map(|bytes| {
                String::from_utf8(bytes)
                    .with_context(|| format!("Expected UTF-8 text in {}", path.display()))
            })
            .transpose()
    }
    pub(crate) fn stage(self, path: PathBuf, text: String) -> Result<Self> {
        self.stage_bytes(path, text.into_bytes())
    }
    pub(crate) fn stage_bytes(mut self, path: PathBuf, after: Vec<u8>) -> Result<Self> {
        if let Some(change) = self.changes.get_mut(&path) {
            if change.before.as_ref() == Some(&after) {
                self.changes.remove(&path);
            } else {
                change.after = after;
            }
        } else {
            let before = read_optional(&path)?;
            if before.as_ref() != Some(&after) {
                self.changes.insert(path, Change { before, after });
            }
        }
        Ok(self)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Blob {
    path: PathBuf,
    sha256: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalChange {
    path: PathBuf,
    before: Option<Blob>,
    after: Blob,
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Prepared,
    Applying,
    Committed,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: u32,
    phase: Phase,
    changes: Vec<JournalChange>,
}

/// Holds an exclusive installer lock until all reads, validation, and writes finish.
/// A journal permits recovery after process termination; it does not make multiple
/// paths simultaneously visible as one atomic filesystem operation.
pub(crate) struct Transaction {
    root: PathBuf,
    directory: PathBuf,
    _lock: File,
}
impl Transaction {
    pub(crate) fn open(project: &Path) -> Result<Self> {
        let root = project
            .canonicalize()
            .with_context(|| format!("Open project {}", project.display()))?;
        let metadata = root.join(".kinu");
        check_path(&root, &metadata)?;
        fs::create_dir_all(&metadata)
            .with_context(|| format!("Create installer metadata {}", metadata.display()))?;
        let path = metadata.join("install.lock");
        check_path(&root, &path)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .with_context(|| format!("Open installer lock {}", path.display()))?;
        let directory = metadata.join("transaction");
        check_path(&root, &directory)?;
        lock.try_lock()
            .map_err(|error| anyhow!("Acquire installer lock {}: {error}", path.display()))?;
        let transaction = Self {
            root,
            directory,
            _lock: lock,
        };
        match transaction.recover() {
            Ok(()) => Ok(transaction),
            Err(error) => transaction.finish(Err(error)),
        }
    }

    /// Completes both success and error paths with an explicit unlock. Closing
    /// one descriptor alone leaves flock held while a forked child has a copy.
    pub(crate) fn execute<T>(project: &Path, action: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let transaction = Self::open(project)?;
        let result = action(&transaction);
        transaction.finish(result)
    }
    fn finish<T>(self, result: Result<T>) -> Result<T> {
        let released = self._lock.unlock().with_context(|| {
            format!(
                "Release installer lock {}",
                self.root.join(".kinu/install.lock").display()
            )
        });
        match (result, released) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
            (Err(error), Err(release)) => Err(anyhow!(
                "{error:#}; also failed to release installer lock: {release:#}"
            )),
        }
    }

    pub(crate) fn commit(&self, plan: Plan) -> Result<Vec<PathBuf>> {
        self.commit_with_observer(plan, |_, _| Ok(()))
    }

    fn commit_with_observer(
        &self,
        plan: Plan,
        after_replace: impl Fn(usize, &Path) -> Result<()>,
    ) -> Result<Vec<PathBuf>> {
        ensure!(
            !self.directory.exists(),
            "Unresolved transaction at {}; retry after resolving recovery errors",
            self.directory.display()
        );
        if plan.changes.is_empty() {
            return Ok(Vec::new());
        }
        for (path, change) in &plan.changes {
            self.destination(path)?;
            ensure!(
                read_optional(path)? == change.before,
                "File changed while preparing installation: {}",
                path.display()
            );
            if path.exists() {
                ensure!(
                    !fs::metadata(path)?.permissions().readonly(),
                    "Refusing to replace read-only file {}",
                    path.display()
                );
            }
        }
        let journal = self.prepare(&plan)?;
        let applied = self.apply(&journal, &after_replace).and_then(|()| {
            self.write_journal(&Journal {
                version: journal.version,
                phase: Phase::Committed,
                changes: journal.changes.clone(),
            })
        });
        match applied {
            Ok(()) => {
                self.clear().context("Installation committed, but metadata cleanup failed; the next command will finish cleanup")?;
                Ok(plan.changes.into_keys().collect())
            }
            Err(error) => match self.rollback(&journal) {
                Ok(()) => {
                    self.clear()?;
                    Err(error.context("Installation failed; all planned files were rolled back"))
                }
                Err(recovery) => Err(anyhow!(
                    "Installation failed: {error:#}. Recovery is blocked: {recovery:#}. Journal retained at {}",
                    self.directory.display()
                )),
            },
        }
    }

    fn destination(&self, path: &Path) -> Result<PathBuf> {
        let relative = path.strip_prefix(&self.root).with_context(|| {
            format!(
                "Installation target {} is outside {}",
                path.display(),
                self.root.display()
            )
        })?;
        validate_relative(relative)?;
        ensure!(
            !relative.starts_with(".kinu"),
            "Installer metadata cannot be an installation target: {}",
            path.display()
        );
        check_path(&self.root, path)?;
        Ok(relative.to_owned())
    }

    fn prepare(&self, plan: &Plan) -> Result<Journal> {
        fs::create_dir(&self.directory)
            .with_context(|| format!("Create transaction {}", self.directory.display()))?;
        fs::create_dir(self.directory.join("before"))?;
        fs::create_dir(self.directory.join("after"))?;
        let mut changes = Vec::new();
        for (index, (path, change)) in plan.changes.iter().enumerate() {
            let before = match &change.before {
                Some(bytes) => {
                    let blob =
                        self.write_blob(PathBuf::from(format!("before/{index:06}")), bytes)?;
                    fs::set_permissions(
                        self.directory.join(&blob.path),
                        fs::metadata(path)?.permissions(),
                    )?;
                    Some(blob)
                }
                None => None,
            };
            let after =
                self.write_blob(PathBuf::from(format!("after/{index:06}")), &change.after)?;
            changes.push(JournalChange {
                path: self.destination(path)?,
                before,
                after,
            });
        }
        let journal = Journal {
            version: 1,
            phase: Phase::Prepared,
            changes,
        };
        self.write_journal(&journal)?;
        Ok(journal)
    }

    fn write_blob(&self, relative: PathBuf, bytes: &[u8]) -> Result<Blob> {
        let path = self.directory.join(&relative);
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&path)
            .with_context(|| format!("Stage transaction data {}", path.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(Blob {
            path: relative,
            sha256: hash(bytes),
        })
    }

    fn read_blob(&self, blob: &Blob) -> Result<Vec<u8>> {
        validate_relative(&blob.path)?;
        let path = self.directory.join(&blob.path);
        check_path(&self.directory, &path)?;
        let bytes =
            fs::read(&path).with_context(|| format!("Read transaction data {}", path.display()))?;
        ensure!(
            hash(&bytes) == blob.sha256,
            "Transaction data checksum mismatch: {}",
            path.display()
        );
        Ok(bytes)
    }

    fn write_journal(&self, journal: &Journal) -> Result<()> {
        let path = self.directory.join("journal.json");
        let before = read_optional(&path)?;
        write_atomic(
            &path,
            &serde_json::to_vec_pretty(journal)?,
            before.as_deref(),
            None,
        )
    }

    fn apply(
        &self,
        journal: &Journal,
        after_replace: &impl Fn(usize, &Path) -> Result<()>,
    ) -> Result<()> {
        self.write_journal(&Journal {
            version: journal.version,
            phase: Phase::Applying,
            changes: journal.changes.clone(),
        })?;
        for (index, change) in journal.changes.iter().enumerate() {
            let path = self.root.join(&change.path);
            self.destination(&path)?;
            let before = change
                .before
                .as_ref()
                .map(|blob| self.read_blob(blob))
                .transpose()?;
            let after = self.read_blob(&change.after)?;
            write_atomic(&path, &after, before.as_deref(), None)?;
            after_replace(index, &path)?;
        }
        Ok(())
    }

    fn rollback(&self, journal: &Journal) -> Result<()> {
        let mut planned = Vec::new();
        for change in &journal.changes {
            let path = self.root.join(&change.path);
            self.destination(&path)?;
            let before = change
                .before
                .as_ref()
                .map(|blob| self.read_blob(blob))
                .transpose()?;
            let after = self.read_blob(&change.after)?;
            let current = read_optional(&path)?;
            ensure!(
                current == before || current.as_ref() == Some(&after),
                "File changed outside the installer; refusing to overwrite it during recovery: {}",
                path.display()
            );
            planned.push((path, before, after, change.before.as_ref()));
        }
        for (path, before, after, blob) in planned.into_iter().rev() {
            if read_optional(&path)? == before {
                continue;
            }
            match before {
                Some(bytes) => {
                    let permissions = fs::metadata(
                        self.directory
                            .join(&blob.expect("Old content must have a backup").path),
                    )?
                    .permissions();
                    write_atomic(&path, &bytes, Some(&after), Some(permissions))?;
                }
                None => {
                    ensure!(
                        read_optional(&path)?.as_ref() == Some(&after),
                        "File changed before recovery deletion: {}",
                        path.display()
                    );
                    fs::remove_file(&path).with_context(|| {
                        format!("Remove newly installed file {}", path.display())
                    })?;
                }
            }
        }
        Ok(())
    }

    fn recover(&self) -> Result<()> {
        if !self.directory.exists() {
            return Ok(());
        }
        let path = self.directory.join("journal.json");
        check_path(&self.directory, &path)?;
        let Some(bytes) = read_optional(&path)? else {
            // Destination writes start only after a complete journal has been committed.
            return self.clear();
        };
        let journal: Journal = serde_json::from_slice(&bytes)
            .with_context(|| format!("Read recovery journal {}", path.display()))?;
        ensure!(
            journal.version == 1,
            "Unsupported recovery journal version {} at {}",
            journal.version,
            path.display()
        );
        let mut destinations = BTreeSet::new();
        for (index, change) in journal.changes.iter().enumerate() {
            self.destination(&self.root.join(&change.path))?;
            ensure!(
                destinations.insert(&change.path),
                "Duplicate recovery destination {}",
                change.path.display()
            );
            ensure!(
                change.after.path == PathBuf::from(format!("after/{index:06}")),
                "Unexpected staged file path in {}",
                path.display()
            );
            if let Some(before) = &change.before {
                ensure!(
                    before.path == PathBuf::from(format!("before/{index:06}")),
                    "Unexpected backup path in {}",
                    path.display()
                );
            }
        }
        if journal.phase != Phase::Committed {
            self.rollback(&journal).with_context(|| {
                format!("Recover interrupted installation from {}", path.display())
            })?;
        }
        self.clear()
    }

    fn clear(&self) -> Result<()> {
        check_path(&self.root, &self.directory)?;
        fs::remove_dir_all(&self.directory)
            .with_context(|| format!("Remove transaction metadata {}", self.directory.display()))
    }
}

fn validate_relative(path: &Path) -> Result<()> {
    ensure!(
        !path.as_os_str().is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
        "Expected a relative transaction path without traversal, got {}",
        path.display()
    );
    Ok(())
}
fn check_path(root: &Path, path: &Path) -> Result<()> {
    let relative = path
        .strip_prefix(root)
        .with_context(|| format!("{} is outside {}", path.display(), root.display()))?;
    let mut current = root.to_path_buf();
    for part in relative.components() {
        ensure!(
            matches!(part, Component::Normal(_)),
            "Invalid transaction path {}",
            path.display()
        );
        current.push(part.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(metadata) => ensure!(
                !metadata.file_type().is_symlink(),
                "Refusing symlink in installation path {}",
                current.display()
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| format!("Inspect {}", current.display()));
            }
        }
    }
    Ok(())
}
fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            ensure!(
                !metadata.file_type().is_symlink(),
                "Refusing symlink {}",
                path.display()
            );
            Ok(Some(
                fs::read(path).with_context(|| format!("Read {}", path.display()))?,
            ))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Inspect {}", path.display())),
    }
}
fn write_atomic(
    path: &Path,
    bytes: &[u8],
    expected: Option<&[u8]>,
    permissions: Option<fs::Permissions>,
) -> Result<()> {
    ensure!(
        read_optional(path)?.as_deref() == expected,
        "File changed before replacement: {}",
        path.display()
    );
    let parent = path.parent().context("Installation target has no parent")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("Create parent directory {}", parent.display()))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    let permissions = match permissions {
        Some(permissions) => Some(permissions),
        None => match fs::metadata(path) {
            Ok(metadata) => Some(metadata.permissions()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("Read permissions for {}", path.display()));
            }
        },
    };
    if let Some(permissions) = permissions {
        temporary.as_file().set_permissions(permissions)?;
    }
    temporary.as_file().sync_all()?;
    ensure!(
        read_optional(path)?.as_deref() == expected,
        "File changed while writing replacement: {}",
        path.display()
    );
    if expected.is_some() {
        temporary.persist(path)
    } else {
        temporary.persist_noclobber(path)
    }
    .with_context(|| format!("Commit file {}", path.display()))?;
    Ok(())
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn fixture() -> tempfile::TempDir {
        let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        std::fs::create_dir(root.path().join("src")).unwrap();
        std::fs::write(root.path().join("src/a.rs"), b"original a").unwrap();
        std::fs::write(root.path().join("src/b.rs"), [0, 255, 1]).unwrap();
        std::fs::write(root.path().join("notes.txt"), b"unrelated notes").unwrap();
        root
    }

    fn plan(root: &std::path::Path) -> Plan {
        Plan::default()
            .stage(root.join("src/a.rs"), "changed a".into())
            .unwrap()
            .stage_bytes(root.join("src/b.rs"), vec![255, 0, 254])
            .unwrap()
            .stage(root.join("src/ui/new.rs"), "new file".into())
            .unwrap()
    }

    fn assert_original(root: &std::path::Path) {
        assert_eq!(std::fs::read(root.join("src/a.rs")).unwrap(), b"original a");
        assert_eq!(std::fs::read(root.join("src/b.rs")).unwrap(), [0, 255, 1]);
        assert!(!root.join("src/ui/new.rs").exists());
        assert_eq!(
            std::fs::read(root.join("notes.txt")).unwrap(),
            b"unrelated notes"
        );
        assert!(!root.join(".kinu/transaction").exists());
    }

    #[test]
    fn explicit_unlock_releases_success_and_error_paths_with_inherited_descriptors() {
        let root = fixture();
        let inherited = Transaction::execute(root.path(), |transaction| {
            Ok(transaction._lock.try_clone()?)
        })
        .unwrap();
        Transaction::execute(root.path(), |_| Ok(())).unwrap();
        drop(inherited);
        let transaction = Transaction::open(root.path()).unwrap();
        let inherited = transaction._lock.try_clone().unwrap();
        let result: Result<()> = transaction.finish(Err(anyhow!("Invalid configuration")));
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Invalid configuration")
        );
        Transaction::execute(root.path(), |_| Ok(())).unwrap();
        drop(inherited);
    }

    #[test]
    fn replacement_failure_rolls_back_every_file_including_binary_assets() {
        for stop_after in 0..3 {
            let root = fixture();
            let transaction = Transaction::open(root.path()).unwrap();
            let error = transaction
                .commit_with_observer(plan(root.path()), |index, _| {
                    anyhow::ensure!(index != stop_after, "Injected replacement failure {index}");
                    Ok(())
                })
                .unwrap_err();
            assert!(format!("{error:#}").contains("Injected replacement failure"));
            assert_original(root.path());
        }
    }

    #[test]
    fn successful_commit_is_idempotent_and_preserves_unrelated_files() {
        let root = fixture();
        let transaction = Transaction::open(root.path()).unwrap();
        let changed = transaction.commit(plan(root.path())).unwrap();
        assert_eq!(changed.len(), 3);
        assert_eq!(
            std::fs::read(root.path().join("src/a.rs")).unwrap(),
            b"changed a"
        );
        assert_eq!(
            std::fs::read(root.path().join("src/b.rs")).unwrap(),
            [255, 0, 254]
        );
        assert_eq!(
            std::fs::read(root.path().join("notes.txt")).unwrap(),
            b"unrelated notes"
        );
        assert!(transaction.commit(plan(root.path())).unwrap().is_empty());
        assert!(!root.path().join(".kinu/transaction").exists());
    }

    #[test]
    fn concurrent_installers_are_rejected_until_the_lock_is_released() {
        let root = fixture();
        Transaction::execute(root.path(), |_| {
            let error = Transaction::open(root.path())
                .err()
                .expect("Second installer must fail while the first operation owns the lock");
            assert!(format!("{error:#}").contains("lock"));
            Ok(())
        })
        .unwrap();
        // Exercise the installer's explicit unlock contract, including inherited descriptors.
        Transaction::execute(root.path(), |_| Ok(())).unwrap();
    }

    fn terminate_during_commit(root: &std::path::Path) {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "transaction::tests::interrupted_commit_is_recovered_on_next_command",
                "--nocapture",
            ])
            .env("KINU_TRANSACTION_TEST_CHILD_ROOT", root)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(86),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn corrupted_backup_blocks_recovery_before_any_destination_changes() {
        let root = fixture();
        terminate_during_commit(root.path());
        let backup = root.path().join(".kinu/transaction/before/000000");
        std::fs::write(&backup, b"corrupted backup").unwrap();
        let error = Transaction::open(root.path())
            .err()
            .expect("Corrupted backup must fail");
        assert!(format!("{error:#}").contains("checksum mismatch"));
        assert_eq!(
            std::fs::read(root.path().join("src/a.rs")).unwrap(),
            b"changed a"
        );
        assert_eq!(
            std::fs::read(root.path().join("src/b.rs")).unwrap(),
            [0, 255, 1]
        );
        std::fs::write(&backup, b"original a").unwrap();
        let _transaction = Transaction::open(root.path()).unwrap();
        assert_original(root.path());
    }

    #[test]
    fn forged_journal_destination_cannot_write_outside_the_project() {
        let root = fixture();
        let outside = tempfile::tempdir().unwrap();
        let external = outside.path().join("external.rs");
        std::fs::write(&external, b"external content").unwrap();
        terminate_during_commit(root.path());
        let path = root.path().join(".kinu/transaction/journal.json");
        let mut journal: Journal = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        journal.changes[0].path = external.clone();
        std::fs::write(&path, serde_json::to_vec(&journal).unwrap()).unwrap();
        let error = Transaction::open(root.path())
            .err()
            .expect("External path must fail");
        assert!(format!("{error:#}").contains("outside"));
        assert_eq!(std::fs::read(external).unwrap(), b"external content");
        assert_eq!(
            std::fs::read(root.path().join("src/a.rs")).unwrap(),
            b"changed a"
        );
    }

    #[test]
    fn failure_to_mark_commit_rolls_back_the_completed_replacements() {
        let root = fixture();
        let transaction = Transaction::open(root.path()).unwrap();
        let error = transaction
            .commit_with_observer(plan(root.path()), |index, _| {
                if index == 2 {
                    let journal = root.path().join(".kinu/transaction/journal.json");
                    std::fs::remove_file(&journal)?;
                    std::fs::create_dir(&journal)?;
                }
                Ok(())
            })
            .unwrap_err();
        assert!(format!("{error:#}").contains("rolled back"));
        assert_original(root.path());
    }

    #[test]
    fn interrupted_commit_is_recovered_on_next_command() {
        const VARIABLE: &str = "KINU_TRANSACTION_TEST_CHILD_ROOT";
        if let Some(root) = std::env::var_os(VARIABLE) {
            let root = std::path::PathBuf::from(root);
            let transaction = Transaction::open(&root).unwrap();
            transaction
                .commit_with_observer(plan(&root), |_, _| {
                    std::process::exit(86);
                })
                .unwrap();
            unreachable!();
        }
        let root = fixture();
        terminate_during_commit(root.path());
        assert_eq!(
            std::fs::read(root.path().join("src/a.rs")).unwrap(),
            b"changed a"
        );
        assert!(root.path().join(".kinu/transaction/journal.json").exists());
        let _transaction = Transaction::open(root.path()).unwrap();
        assert_original(root.path());
    }

    #[test]
    fn external_edits_are_preserved_and_block_unsafe_recovery() {
        let root = fixture();
        let transaction = Transaction::open(root.path()).unwrap();
        let error = transaction
            .commit_with_observer(plan(root.path()), |index, _| {
                if index == 0 {
                    std::fs::write(root.path().join("src/b.rs"), b"application edit")?;
                }
                Ok(())
            })
            .unwrap_err();
        assert!(format!("{error:#}").contains("changed"));
        assert_eq!(
            std::fs::read(root.path().join("src/b.rs")).unwrap(),
            b"application edit"
        );
        assert!(root.path().join(".kinu/transaction/journal.json").exists());
        drop(transaction);
        assert!(Transaction::open(root.path()).is_err());
        assert_eq!(
            std::fs::read(root.path().join("src/b.rs")).unwrap(),
            b"application edit"
        );
        std::fs::write(root.path().join("src/b.rs"), [0, 255, 1]).unwrap();
        let _transaction = Transaction::open(root.path()).unwrap();
        assert_original(root.path());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_destinations_are_rejected_before_source_files_change() {
        let root = fixture();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("file.rs"), b"outside content").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("src/escape")).unwrap();
        let transaction = Transaction::open(root.path()).unwrap();
        let staged = plan(root.path())
            .stage(
                root.path().join("src/escape/file.rs"),
                "must not write".into(),
            )
            .unwrap();
        let error = transaction.commit(staged).unwrap_err();
        assert!(format!("{error:#}").contains("symlink"), "{error:#}");
        assert_eq!(
            std::fs::read(outside.path().join("file.rs")).unwrap(),
            b"outside content"
        );
        assert_original(root.path());
    }
}
