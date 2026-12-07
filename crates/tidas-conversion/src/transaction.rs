use std::path::Path;

use tidas_runtime::{StagedDirectory as RuntimeStagedDirectory, StagedDirectoryError};

use crate::ConversionError;

pub struct StagedDirectory(RuntimeStagedDirectory);

impl StagedDirectory {
    pub fn new(target: &Path) -> Result<Self, ConversionError> {
        RuntimeStagedDirectory::new(target, ".tidas-conversion-", ".tidas-conversion-backup-")
            .map(Self)
            .map_err(map_staged_error)
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn commit(self) -> Result<(), ConversionError> {
        self.0.commit().map_err(map_staged_error)
    }
}

fn map_staged_error(error: StagedDirectoryError) -> ConversionError {
    match error {
        StagedDirectoryError::OutputNotDirectory(path) => ConversionError::OutputNotDirectory(path),
        StagedDirectoryError::CommitRollback { source, restore } => {
            ConversionError::CommitRollback { source, restore }
        }
        StagedDirectoryError::Io(source) => ConversionError::Io(source),
    }
}
