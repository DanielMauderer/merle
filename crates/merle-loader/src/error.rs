use core::fmt;
use std::{error::Error, io, path::PathBuf};

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
use merle_photo::PhotoError;

#[derive(Debug)]
pub enum LoaderError {
    CacheInit,
    ReadDir { path: PathBuf, source: io::Error },
    NotInDirectory { path: PathBuf },
    LoadImage { path: PathBuf, source: Box<PhotoError> },
    Spawn(io::Error),
}

impl fmt::Display for LoaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CacheInit => write!(f, "cannot create LRUCache"),
            Self::ReadDir { path, .. } => write!(f, "cannot read directory {}", path.display()),
            Self::NotInDirectory { path } => {
                write!(f, "{} is not a supported image in its directory", path.display())
            }
            Self::LoadImage { path, .. } => write!(f, "cannot read image {}", path.display()),
            Self::Spawn(_) => f.write_str("cannot start loader thread"),
        }
    }
}

impl Error for LoaderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ReadDir { source, .. } | Self::Spawn(source) => Some(source),
            Self::CacheInit | Self::NotInDirectory { .. } => None,
            Self::LoadImage { source, .. } => Some(source.as_ref()),
        }
    }
}
