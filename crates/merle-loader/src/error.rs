use core::fmt;
use std::{error::Error, io, path::PathBuf};

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
use merle_photo::PhotoError;

#[derive(Debug)]
pub enum LoaderError {
    ReadDir { path: PathBuf, source: io::Error },
    NotInDirectory { path: PathBuf },
    Unsupported { path: PathBuf },
    LoadImage { path: PathBuf, source: Box<PhotoError> },
    DecodePanic { path: PathBuf },
    Unknown,
    Spawn(io::Error),
    MissingDirectory { path: PathBuf },
    Copy { from: PathBuf, to: PathBuf, source: io::Error },
    Cancelled,
}

impl fmt::Display for LoaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadDir { path, .. } => write!(f, "cannot read directory {}", path.display()),
            Self::NotInDirectory { path } => {
                write!(f, "{} is not in its directory", path.display())
            }
            Self::Unsupported { path } => {
                write!(f, "{} is not a supported file type", path.display())
            }
            Self::LoadImage { path, .. } => write!(f, "cannot read image {}", path.display()),
            // The panic message itself already went to the panic hook.
            Self::DecodePanic { path } => write!(f, "decoder crashed on {}", path.display()),
            Self::Spawn(_) => f.write_str("cannot start loader thread"),
            Self::Unknown => f.write_str("Unknown"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::MissingDirectory { path } => {
                write!(f, "directory {} does not exist", path.display())
            }
            Self::Copy { from, to, .. } => {
                write!(f, "cannot copy {} to {}", from.display(), to.display())
            }
        }
    }
}

impl Error for LoaderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ReadDir { source, .. } | Self::Spawn(source) | Self::Copy { source, .. } => {
                Some(source)
            }
            Self::NotInDirectory { .. }
            | Self::Unsupported { .. }
            | Self::DecodePanic { .. }
            | Self::MissingDirectory { .. }
            | Self::Cancelled
            | Self::Unknown => None,
            Self::LoadImage { source, .. } => Some(source.as_ref()),
        }
    }
}
