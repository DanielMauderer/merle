// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use xmp_toolkit::{ToStringOptions, XmpError, XmpMeta, xmp_ns};

use crate::{CullError, Rating};

/// Everything merle keeps in a photo's XMP sidecar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidecarData {
    pub rating: Rating,
}

/// The XMP sidecar of one photo. Only the store's writer thread owns these,
/// so there is exactly one per path and no locking.
#[derive(Debug)]
pub(crate) struct MerleSidecar {
    path: PathBuf,
    read_hash: Option<u64>,
    data: SidecarData,
    read_only: bool,
}

impl MerleSidecar {
    /// Reads the sidecar of `photo`. A missing sidecar is not an error.
    pub(crate) fn load(photo: &Path) -> Result<Self, CullError> {
        let path = to_sidecar_path(photo);
        let (meta, read_hash) = load(&path)?;
        let data = read_data(&meta, &path)?;
        Ok(Self { path, read_hash, data, read_only: false })
    }

    /// A sidecar that could not be read: shows as unrated and refuses every
    /// write, so an unreadable file is never overwritten.
    pub(crate) fn read_only(photo: &Path) -> Self {
        Self {
            path: to_sidecar_path(photo),
            read_hash: None,
            data: SidecarData::default(),
            read_only: true,
        }
    }

    pub(crate) fn data(&self) -> &SidecarData {
        &self.data
    }

    pub(crate) fn set_rating(&mut self, rating: Rating) -> Result<(), CullError> {
        let mut data = self.data.clone();
        data.rating = rating;
        self.update_data(data)
    }

    /// Writes `data`, unless the file changed on disk since it was read: then
    /// the disk version is loaded instead and the write is dropped.
    fn update_data(&mut self, data: SidecarData) -> Result<(), CullError> {
        let xmp_err = |source| CullError::Xmp { path: self.path.clone(), source };
        let write_err = |source| CullError::Write { path: self.path.clone(), source };

        if self.read_only {
            return Err(CullError::SidecarReadOnly { path: self.path.clone() });
        }

        let (mut meta, disk_hash) = load(&self.path)?;
        if disk_hash != self.read_hash {
            let disk_data = read_data(&meta, &self.path)?;
            self.read_hash = disk_hash;
            self.data = disk_data;
            return Err(CullError::SidecarConflict { path: self.path.clone() });
        }

        write_data(&data, &mut meta).map_err(xmp_err)?;
        let text = meta
            .to_string_with_options(ToStringOptions::default().omit_packet_wrapper())
            .map_err(xmp_err)?;

        let tmp_path = self.path.with_added_extension("tmp");
        let write_tmp = || -> io::Result<()> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()
        };
        if let Err(source) = write_tmp().and_then(|()| std::fs::rename(&tmp_path, &self.path)) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(write_err(source));
        }

        self.read_hash = Some(content_hash(&text));
        self.data = data;
        Ok(())
    }
}

fn load(sidecar_path: &Path) -> Result<(XmpMeta, Option<u64>), CullError> {
    let xmp_err = |source| CullError::Xmp { path: sidecar_path.to_owned(), source };
    match std::fs::read_to_string(sidecar_path) {
        Ok(text) => Ok((text.parse::<XmpMeta>().map_err(xmp_err)?, Some(content_hash(&text)))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Ok((XmpMeta::new().map_err(xmp_err)?, None))
        }
        Err(source) => Err(CullError::Read { path: sidecar_path.to_owned(), source }),
    }
}

fn read_data(meta: &XmpMeta, sidecar_path: &Path) -> Result<SidecarData, CullError> {
    let rating = match meta.property(xmp_ns::XMP, "Rating") {
        None => Rating::default(),
        Some(raw) => {
            raw.value.trim().parse::<i32>().ok().and_then(|v| Rating::try_from(v).ok()).ok_or_else(
                || CullError::InvalidRating {
                    path: sidecar_path.to_owned(),
                    value: raw.value.clone(),
                },
            )?
        }
    };

    Ok(SidecarData { rating })
}

fn write_data(data: &SidecarData, meta: &mut XmpMeta) -> Result<(), XmpError> {
    meta.set_property_i32(xmp_ns::XMP, "Rating", &i32::from(data.rating).into())
}

fn content_hash(text: &str) -> u64 {
    let mut s = DefaultHasher::new();
    text.hash(&mut s);
    s.finish()
}

fn to_sidecar_path(photo: &Path) -> PathBuf {
    photo.with_added_extension("xmp")
}
