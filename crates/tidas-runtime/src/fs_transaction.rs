use std::fs;
use std::path::{Component, Path, PathBuf};

use tempfile::{Builder, TempDir};
use thiserror::Error;

/// Return true when `name` is a single path component portable across Linux,
/// macOS, and Windows (rejecting empty names, trailing spaces/dots, control
/// characters, path separators/reserved characters, and Windows device names).
#[must_use]
pub fn is_portable_component(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|character| character.is_control() || r#"<>:"/\|?*"#.contains(character))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

/// Return the parent directory of `path`, mapping bare relative names (whose
/// `Path::parent()` is `Some("")`) and rootless paths to `"."`.
#[must_use]
pub fn parent_dir_or_current(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Reject any output path that is equal to, nested inside, or an ancestor of `input`.
///
/// Resolves each path by canonicalizing its deepest existing ancestor and
/// lexically applying any non-existent trailing segments without creating directories.
pub fn reject_overlapping_output(input: &Path, output: &Path) -> Result<(), PathOverlapError> {
    if output.as_os_str().is_empty() {
        return Err(PathOverlapError::InvalidOutput(output.to_path_buf()));
    }
    let input = resolve_path_for_overlap(input)?;
    let output = resolve_path_for_overlap(output)?;
    if output.starts_with(&input) || input.starts_with(&output) {
        return Err(PathOverlapError::OverlappingOutput(output));
    }
    Ok(())
}

fn resolve_path_for_overlap(path: &Path) -> std::io::Result<PathBuf> {
    if let Ok(canonical) = fs::canonicalize(path) {
        return Ok(canonical);
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut current = absolute.as_path();
    let mut suffix = Vec::new();
    let mut resolved = loop {
        match fs::canonicalize(current) {
            Ok(canonical) => break canonical,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let Some(parent) = current.parent() else {
                    return Err(error);
                };
                if parent == current {
                    return Err(error);
                }
                if let Some(component) = current.components().next_back() {
                    suffix.push(component);
                }
                current = parent;
            }
            Err(error) => return Err(error),
        }
    };
    for component in suffix.into_iter().rev() {
        match component {
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
            Component::ParentDir => {
                resolved.pop();
            }
            Component::Normal(segment) => resolved.push(segment),
        }
    }
    Ok(resolved)
}

#[derive(Debug, Error)]
pub enum PathOverlapError {
    #[error("output path is invalid: {0}")]
    InvalidOutput(PathBuf),
    #[error("output directory overlaps input path: {0}")]
    OverlappingOutput(PathBuf),
    #[error("failed to resolve path for overlap check: {0}")]
    Io(#[from] std::io::Error),
}

pub struct StagedDirectory {
    target: PathBuf,
    staging: TempDir,
    backup_prefix: &'static str,
}

impl StagedDirectory {
    pub fn new(
        target: &Path,
        staging_prefix: &'static str,
        backup_prefix: &'static str,
    ) -> Result<Self, StagedDirectoryError> {
        let parent = parent_dir_or_current(target);
        fs::create_dir_all(parent)?;
        let staging = Builder::new().prefix(staging_prefix).tempdir_in(parent)?;
        Ok(Self {
            target: target.to_path_buf(),
            staging,
            backup_prefix,
        })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        self.staging.path()
    }

    pub fn commit(self) -> Result<(), StagedDirectoryError> {
        let parent = parent_dir_or_current(&self.target);
        match fs::symlink_metadata(&self.target) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return fs::rename(self.staging.path(), &self.target)
                    .map_err(StagedDirectoryError::Io);
            }
            Err(error) => return Err(StagedDirectoryError::Io(error)),
            Ok(metadata) => {
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err(StagedDirectoryError::OutputNotDirectory(self.target));
                }
            }
        }
        let backup = Builder::new()
            .prefix(self.backup_prefix)
            .tempdir_in(parent)?;
        let previous = backup.path().join("previous");
        fs::rename(&self.target, &previous)?;
        if let Err(source) = fs::rename(self.staging.path(), &self.target) {
            return match fs::rename(&previous, &self.target) {
                Ok(()) => Err(StagedDirectoryError::Io(source)),
                Err(restore) => {
                    let _preserved_backup = backup.keep();
                    Err(StagedDirectoryError::CommitRollback { source, restore })
                }
            };
        }
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum StagedDirectoryError {
    #[error("output path exists and is not a directory: {0}")]
    OutputNotDirectory(PathBuf),
    #[error(
        "failed to commit output directory and restore previous output: commit={source}; restore={restore}"
    )]
    CommitRollback {
        source: std::io::Error,
        restore: std::io::Error,
    },
    #[error("staged directory I/O failed: {0}")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn portable_component_rejects_windows_and_control_hazards() {
        for valid in [
            "a.json",
            "01.00.000",
            "COM0",
            "COM10.json",
            "LPT0",
            "console.xml",
            "data_set-1",
        ] {
            assert!(is_portable_component(valid), "expected portable: {valid}");
        }
        for invalid in [
            "",
            ".",
            "..",
            "trailing.",
            "trailing ",
            "a/b",
            r"a\b",
            "a:b",
            "bad*name",
            "bad\0name",
            "CON",
            "con.txt",
            "PRN.json",
            "AUX",
            "NUL.xml",
            "COM1",
            "com9.json",
            "LPT1",
            "lpt9.xml",
        ] {
            assert!(
                !is_portable_component(invalid),
                "expected non-portable: {invalid:?}"
            );
        }
    }

    #[test]
    fn parent_dir_or_current_maps_bare_relative_paths_to_current_directory() {
        assert_eq!(parent_dir_or_current(Path::new("out")), Path::new("."));
        assert_eq!(parent_dir_or_current(Path::new("./out")), Path::new("."));
        assert_eq!(parent_dir_or_current(Path::new("a/b")), Path::new("a"));
        assert_eq!(parent_dir_or_current(Path::new("/out")), Path::new("/"));
    }

    #[test]
    fn overlap_check_rejects_both_directions_and_never_creates_parents() {
        let root = tempdir().unwrap();
        let work = root.path().join("work");
        let input = work.join("in");
        fs::create_dir_all(&input).unwrap();

        // Output inside input (including non-existent deep child) is rejected without creating dirs.
        let deep_nested = input.join("a/b/out");
        assert!(matches!(
            reject_overlapping_output(&input, &deep_nested),
            Err(PathOverlapError::OverlappingOutput(_))
        ));
        assert!(!input.join("a").exists());

        // Output equal to input is rejected.
        assert!(matches!(
            reject_overlapping_output(&input, &input),
            Err(PathOverlapError::OverlappingOutput(_))
        ));

        // Output as ancestor of input is rejected (prevents deleting input on commit).
        assert!(matches!(
            reject_overlapping_output(&input, &work),
            Err(PathOverlapError::OverlappingOutput(_))
        ));

        // Output as ancestor of a file input is also rejected.
        let input_file = input.join("source.csv");
        fs::write(&input_file, b"data").unwrap();
        assert!(matches!(
            reject_overlapping_output(&input_file, &work),
            Err(PathOverlapError::OverlappingOutput(_))
        ));

        // Non-existent parent traversal back into input is rejected.
        let dotdot = work.join("missing/../in/out");
        assert!(matches!(
            reject_overlapping_output(&input, &dotdot),
            Err(PathOverlapError::OverlappingOutput(_))
        ));

        // Disjoint sibling (including shared string prefix and non-existent parent) is allowed without creating dirs.
        let sibling = work.join("in2");
        assert!(reject_overlapping_output(&input, &sibling).is_ok());
        let nested_new = work.join("dist/v1/out");
        assert!(reject_overlapping_output(&input, &nested_new).is_ok());
        assert!(!work.join("dist").exists());
    }

    #[test]
    fn staged_directory_commits_replaces_and_rejects_non_directory_targets() {
        let root = tempdir().unwrap();
        let target = root.path().join("nested/out");

        let first = StagedDirectory::new(&target, ".test-stage-", ".test-backup-").unwrap();
        fs::write(first.path().join("marker"), b"v1").unwrap();
        first.commit().unwrap();
        assert_eq!(fs::read(target.join("marker")).unwrap(), b"v1");

        let second = StagedDirectory::new(&target, ".test-stage-", ".test-backup-").unwrap();
        fs::write(second.path().join("marker"), b"v2").unwrap();
        second.commit().unwrap();
        assert_eq!(fs::read(target.join("marker")).unwrap(), b"v2");

        let file_target = root.path().join("file");
        fs::write(&file_target, b"keep").unwrap();
        let blocked = StagedDirectory::new(&file_target, ".test-stage-", ".test-backup-").unwrap();
        assert!(matches!(
            blocked.commit(),
            Err(StagedDirectoryError::OutputNotDirectory(path)) if path == file_target
        ));
        assert_eq!(fs::read(&file_target).unwrap(), b"keep");
    }
}
