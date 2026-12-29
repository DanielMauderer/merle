// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder of photos: ordered listing, prev/next navigation and background
//! preloading of neighbours. Decoding a single file lives in `merle-photo`.
mod error;
mod image_loader;
mod directory_loader;

pub use crate::error::LoaderError;
pub use crate::directory_loader::{MerleDirectoryLoader, DirectoryEntity};
pub use crate::image_loader::{Command, LoaderHandle, MerleImageLoader};
