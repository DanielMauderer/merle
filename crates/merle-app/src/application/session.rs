use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use merle_loader::{DirectoryEntity, LoaderError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewSessionInfo {
    pub(crate) origin_dir: PathBuf,
    pub(crate) destination_dir: PathBuf,
    pub(crate) max_burst_offset: Duration,
}

#[derive(Debug)]
pub(crate) struct Session {
    origin_dir: PathBuf,
    destination_dir: PathBuf,
    max_burst_offset: Duration,
    images: Vec<DirectoryEntity>,
}

impl Session {
    pub(crate) fn try_new(info: NewSessionInfo) -> Result<Self, LoaderError> {
        Err(LoaderError::Unknown)
        //let images = merle_loader::MerleDirectoryLoader::new(&info.origin_dir).entities()?;

        //Ok(Self {
        //    origin_dir: info.origin_dir,
         //   destination_dir: info.destination_dir,
          //  max_burst_offset: info.max_burst_offset,
           // images,
        //})
    }

    pub(crate) fn origin_dir(&self) -> &Path {
        &self.origin_dir
    }

    pub(crate) fn destination_dir(&self) -> &Path {
        &self.destination_dir
    }

    pub(crate) fn max_burst_offset(&self) -> Duration {
        self.max_burst_offset
    }

    pub(crate) fn images(&self) -> impl Iterator<Item = &DirectoryEntity> {
        self.images.iter()
    }
}
