use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use merle_photo::PhotoKind;

use crate::LoaderError;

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
        let read_dir = std::fs::read_dir(&self.path)
            .map_err(|source| LoaderError::ReadDir { path: self.path.clone(), source })?;
        let mut files: Vec<DirectoryEntity> = read_dir
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && PhotoKind::from_path(p).is_some())
            .filter_map(|p| p.file_name().map(|name| DirectoryEntity { name: name.to_os_string() }))
            .collect();
        files.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(files)
    }
}
