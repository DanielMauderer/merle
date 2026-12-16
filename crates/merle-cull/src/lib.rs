// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Culling logic: decisions, undo, persistence and the tournament mode.

mod error;
mod rating;
mod sidecar;
mod store;

pub use crate::error::CullError;
pub use crate::rating::{Rating, RatingChange};
pub use crate::sidecar::SidecarData;
pub use crate::store::{SidecarStore, SidecarUpdate};
