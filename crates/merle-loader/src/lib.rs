// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder of photos: ordered listing, prev/next navigation and background
//! preloading of neighbours. Decoding a single file lives in `merle-photo`.
mod directory_loader;
mod error;
mod image_loader;
mod listing;

pub use crate::directory_loader::{DirectoryEntity, MerleDirectoryLoader};
pub use crate::error::LoaderError;
pub use crate::image_loader::{Command, LoaderHandle, MerleImageLoader};
