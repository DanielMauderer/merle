// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
use rawler::RawlerError;
use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum PhotoError {
    Read { path: PathBuf, source: io::Error },
    Write { path: PathBuf, source: io::Error },
    Decode { path: PathBuf, source: Box<RawlerError> },
    Preview { path: PathBuf, source: Box<RawlerError> },
    Metadata { path: PathBuf, source: Box<RawlerError> },
    NoPreview { path: PathBuf },
    SidecarConflict { path: PathBuf },
    SidecarReadOnly { path: PathBuf },
    Sidecar { path: PathBuf, source: xmp_toolkit::XmpError },
    InvalidRating { path: PathBuf, value: String },
}

impl fmt::Display for PhotoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, .. } => write!(f, "cannot read {}", path.display()),
            Self::Write { path, .. } => write!(f, "cannot write {}", path.display()),
            Self::Decode { path, .. } => write!(f, "cannot decode {}", path.display()),
            Self::Preview { path, .. } => {
                write!(f, "cannot extract preview from {}", path.display())
            }
            Self::Metadata { path, .. } => {
                write!(f, "cannot extract Metadata from {}", path.display())
            }
            Self::NoPreview { path } => write!(f, "{} has no embedded preview", path.display()),
            Self::SidecarConflict { path } => write!(f, "{} has conflicts", path.display()),
            Self::SidecarReadOnly { path } => {
                write!(
                    f,
                    "{} was unreadable when the photo was opened, not overwriting it",
                    path.display()
                )
            }
            Self::Sidecar { path, .. } => write!(f, "cannot open XMP for {}", path.display()),
            Self::InvalidRating { path, value } => {
                write!(f, "invalid xmp:Rating {value:?} in {}", path.display())
            }
        }
    }
}

impl Error for PhotoError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
            Self::Decode { source, .. }
            | Self::Preview { source, .. }
            | Self::Metadata { source, .. } => Some(source.as_ref()),
            Self::Sidecar { source, .. } => Some(source),
            Self::NoPreview { .. }
            | Self::InvalidRating { .. }
            | Self::SidecarConflict { .. }
            | Self::SidecarReadOnly { .. } => None,
        }
    }
}
