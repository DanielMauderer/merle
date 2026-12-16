// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// Reading or writing a rating sidecar failed. `path` is always the sidecar,
/// not the photo.
#[derive(Debug)]
pub enum CullError {
    Read { path: PathBuf, source: io::Error },
    Write { path: PathBuf, source: io::Error },
    Xmp { path: PathBuf, source: xmp_toolkit::XmpError },
    InvalidRating { path: PathBuf, value: String },
    SidecarConflict { path: PathBuf },
    SidecarReadOnly { path: PathBuf },
}

impl fmt::Display for CullError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, .. } => write!(f, "cannot read {}", path.display()),
            Self::Write { path, .. } => write!(f, "cannot write {}", path.display()),
            Self::Xmp { path, .. } => write!(f, "cannot parse XMP in {}", path.display()),
            Self::InvalidRating { path, value } => {
                write!(f, "invalid xmp:Rating {value:?} in {}", path.display())
            }
            Self::SidecarConflict { path } => write!(
                f,
                "{} changed on disk since it was read, reloaded it and dropped the new rating",
                path.display()
            ),
            Self::SidecarReadOnly { path } => write!(
                f,
                "{} was unreadable when the photo was opened, not overwriting it",
                path.display()
            ),
        }
    }
}

impl Error for CullError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
            Self::Xmp { source, .. } => Some(source),
            Self::InvalidRating { .. }
            | Self::SidecarConflict { .. }
            | Self::SidecarReadOnly { .. } => None,
        }
    }
}
