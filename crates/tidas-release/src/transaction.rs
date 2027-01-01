use std::fs;
use std::path::Path;

use tidas_runtime::{
    PathOverlapError, StagedDirectory as RuntimeStagedDirectory, StagedDirectoryError,
};

use crate::ReleaseError;

pub struct StagedDirectory(RuntimeStagedDirectory);

impl StagedDirectory {
    pub fn new(target: &Path) -> Result<Self, ReleaseError> {
        RuntimeStagedDirectory::new(target, ".tidas-release-", ".tidas-release-backup-")
            .map(Self)
            .map_err(map_staged_error)
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn commit(self) -> Result<(), ReleaseError> {
        self.0.commit().map_err(map_staged_error)
    }
}

fn map_staged_error(error: StagedDirectoryError) -> ReleaseError {
    match error {
        StagedDirectoryError::OutputNotDirectory(path) => ReleaseError::OutputNotDirectory(path),
        StagedDirectoryError::CommitRollback {
            source, restore, ..
        } => ReleaseError::CommitRollback { source, restore },
        StagedDirectoryError::Io(source) => ReleaseError::Io(source),
    }
}

pub fn reject_overlapping_output(input: &Path, output: &Path) -> Result<(), ReleaseError> {
    tidas_runtime::reject_overlapping_output(input, output).map_err(|error| match error {
        PathOverlapError::InvalidOutput(path) | PathOverlapError::OverlappingOutput(path) => {
            ReleaseError::OutputInsideInput(path)
        }
        PathOverlapError::Io(source) => ReleaseError::Io(source),
    })
}

pub fn remove_internal_ilcd(ilcd_dir: &Path) -> Result<(), ReleaseError> {
    fs::remove_dir_all(ilcd_dir)?;
    Ok(())
}

pub fn flatten_packages(staging: &Path) -> Result<(), ReleaseError> {
    let packages = staging.join("packages");
    for entry in fs::read_dir(&packages)? {
        let entry = entry?;
        fs::rename(entry.path(), staging.join(entry.file_name()))?;
    }
    fs::remove_dir(packages)?;
    Ok(())
}
