// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder of photos: ordered listing, prev/next navigation and background
//! preloading of neighbours. Decoding a single file lives in `merle-photo`.
//!
//! Placeholder: no functionality yet.
mod cache;
mod error;
mod handle;
mod loader;
mod pool;

pub use crate::error::LoaderError;
pub use crate::handle::{Command, LoaderHandle};
pub use crate::loader::MerleLoader;
