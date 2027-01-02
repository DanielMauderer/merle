use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::LoaderError;
use crate::listing::photo_paths;

#[derive(Debug)]
pub struct DirectoryEntity {
    pub name: OsString,
}

#[derive(Debug)]
pub struct MerleDirectoryLoader {
    path: PathBuf,
}

impl MerleDirectoryLoader {
    #[must_use]
    pub fn new(path: &Path) -> Self {
        Self { path: path.to_path_buf() }
    }

    pub fn entities(&self) -> Result<Vec<DirectoryEntity>, LoaderError> {
        photo_paths(&self.path)?
            .into_iter()
            .map(|p| {
                let name = p.file_name().ok_or(LoaderError::Unsupported { path: p.clone() })?;
                Ok(DirectoryEntity { name: name.to_os_string() })
            })
            .collect()
    }
}
