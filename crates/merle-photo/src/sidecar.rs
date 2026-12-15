use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use merle_cull::Rating;
use tracing::warn;
use xmp_toolkit::{ToStringOptions, XmpError, XmpMeta, xmp_ns};

use crate::PhotoError;

#[derive(Debug, Clone, Default)]
pub struct MerleSidecarData {
    rating: Rating,
}

#[derive(Debug, Clone, Default)]
pub struct MerleSidecar {
    path: PathBuf,
    read_hash: Option<u64>,
    data: MerleSidecarData,
    read_only: bool,
}

impl MerleSidecar {
    #[must_use]
    pub fn new(path: &Path) -> Self {
        let sidecar_path = to_sidecar_path(path);
        let loaded = load(&sidecar_path)
            .and_then(|(meta, read_hash)| Ok((read_data(&meta, &sidecar_path)?, read_hash)));
        match loaded {
            Ok((data, read_hash)) => Self { path: sidecar_path, read_hash, data, read_only: false },
            Err(err) => {
                warn!(error = %err, "sidecar unreadable, not saving ratings for this photo");
                Self {
                    path: sidecar_path,
                    read_hash: None,
                    data: MerleSidecarData::default(),
                    read_only: true,
                }
            }
        }
    }

    #[must_use]
    pub fn rating(&self) -> Rating {
        self.data.rating
    }

    pub fn set_rating(&mut self, rating: Rating) -> Result<(), PhotoError> {
        self.update_data(MerleSidecarData { rating })
    }

    pub fn update_data(&mut self, data: MerleSidecarData) -> Result<(), PhotoError> {
        let sidecar_err = |source| PhotoError::Sidecar { path: self.path.clone(), source };
        let write_err = |source| PhotoError::Write { path: self.path.clone(), source };

        if self.read_only {
            return Err(PhotoError::SidecarReadOnly { path: self.path.clone() });
        }

        let (mut meta, disk_hash) = load(&self.path)?;
        if disk_hash != self.read_hash {
            let disk_data = read_data(&meta, &self.path)?;
            self.read_hash = disk_hash;
            self.data = disk_data;
            return Err(PhotoError::SidecarConflict { path: self.path.clone() });
        }

        write_data(&data, &mut meta).map_err(sidecar_err)?;
        let text = meta
            .to_string_with_options(ToStringOptions::default().omit_packet_wrapper())
            .map_err(sidecar_err)?;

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

fn load(sidecar_path: &Path) -> Result<(XmpMeta, Option<u64>), PhotoError> {
    let sidecar_err = |source| PhotoError::Sidecar { path: sidecar_path.to_owned(), source };
    match std::fs::read_to_string(sidecar_path) {
        Ok(text) => Ok((text.parse::<XmpMeta>().map_err(sidecar_err)?, Some(content_hash(&text)))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Ok((XmpMeta::new().map_err(sidecar_err)?, None))
        }
        Err(source) => Err(PhotoError::Read { path: sidecar_path.to_owned(), source }),
    }
}

fn read_data(meta: &XmpMeta, sidecar_path: &Path) -> Result<MerleSidecarData, PhotoError> {
    let rating = match meta.property(xmp_ns::XMP, "Rating") {
        None => Rating::default(),
        Some(raw) => {
            raw.value.trim().parse::<i32>().ok().and_then(|v| Rating::try_from(v).ok()).ok_or_else(
                || PhotoError::InvalidRating {
                    path: sidecar_path.to_owned(),
                    value: raw.value.clone(),
                },
            )?
        }
    };

    Ok(MerleSidecarData { rating })
}

fn write_data(data: &MerleSidecarData, meta: &mut XmpMeta) -> Result<(), XmpError> {
    meta.set_property_i32(xmp_ns::XMP, "Rating", &i32::from(data.rating).into())
}

fn content_hash(text: &String) -> u64 {
    let mut s = DefaultHasher::new();
    text.hash(&mut s);
    s.finish()
}

fn to_sidecar_path(path: &Path) -> PathBuf {
    path.with_added_extension("xmp")
}
