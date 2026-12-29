use std::{
    ffi::{OsString, os_str}, path::{Path, PathBuf},
};

use merle_photo::PhotoKind;

use crate::LoaderError;

pub struct DirectoryEntity {
    pub name: OsString,
}

pub struct MerleDirectoryLoader {
    path: PathBuf,
}

impl MerleDirectoryLoader {
    pub fn new(path: &Path) -> Self {
        Self { path: path.to_path_buf() }
    }

    pub fn entities(&self) -> Result<Vec<DirectoryEntity>, LoaderError> {
        let read_dir = std::fs::read_dir(&self.path)
            .map_err(|source| LoaderError::ReadDir { path: self.path.to_owned(), source })?;
        let mut files: Vec<DirectoryEntity> = read_dir
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && PhotoKind::from_path(p).is_some())
            .map(|p| DirectoryEntity {
                name: p
                    .file_name()
                    .ok_or(LoaderError::Unsupported { path: p.clone() })
                    .unwrap()
                    .to_os_string(),
            })
            .collect();
        fn fun_name(e: &DirectoryEntity) -> OsString {
            e.name.to_owned()
        }
        files.sort_by_key(fun_name);
        Ok(files)
    }
}
