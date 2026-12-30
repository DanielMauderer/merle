// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loading full images of one folder: the navigation state, the loader thread,
//! the decode worker pool and the decoded-image cache.
mod cache;
mod handle;
mod loader;
mod pool;

pub use self::handle::{Command, LoaderHandle};
pub use self::loader::MerleImageLoader;
