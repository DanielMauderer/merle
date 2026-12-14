use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use xmp_toolkit::{ToStringOptions, XmpError, XmpMeta, xmp_ns};

use crate::PhotoError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rating {
    Rejected,
    #[default]
    Unrated,
    One,
    Two,
    Three,
    Four,
    Five,
}

impl TryFrom<i32> for Rating {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Ok(match value {
            -1 => Self::Rejected,
            0 => Self::Unrated,
            1 => Self::One,
            2 => Self::Two,
            3 => Self::Three,
            4 => Self::Four,
            5 => Self::Five,
            other => return Err(other),
        })
    }
}

impl From<Rating> for i32 {
    fn from(rating: Rating) -> Self {
        match rating {
            Rating::Rejected => -1,
            Rating::Unrated => 0,
            Rating::One => 1,
            Rating::Two => 2,
            Rating::Three => 3,
            Rating::Four => 4,
            Rating::Five => 5,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MerleSidecarData {
    rating: Rating,
}

#[derive(Debug, Clone, Default)]
pub struct MerleSidecar {
    path: PathBuf,
    read_hash: Option<u64>,
    data: MerleSidecarData,
}

impl MerleSidecar {
    pub fn new(path: &Path) -> Result<Self, PhotoError> {
        let sidecar_path = to_sidecar_path(path);
        let sidecar_err = |source| PhotoError::Sidecar { path: path.to_owned(), source };

        let (meta, read_hash) = match std::fs::read_to_string(&sidecar_path) {
            Ok(text) => (text.parse::<XmpMeta>().map_err(sidecar_err)?, Some(content_hash(&text))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                (XmpMeta::new().map_err(sidecar_err)?, None)
            }
            Err(source) => return Err(PhotoError::Read { path: sidecar_path, source }),
        };

        let data = read_data(&meta, &sidecar_path)?;

        Ok(Self { path: sidecar_path, read_hash, data })
    }

    pub fn update_data(&mut self, data: MerleSidecarData) -> Result<(), PhotoError> {
        let sidecar_err = |source| PhotoError::Sidecar { path: self.path.clone(), source };
        let write_err = |source| PhotoError::Write { path: self.path.clone(), source };

        let mut meta = match std::fs::read_to_string(&self.path) {
            Ok(text) if Some(content_hash(&text)) == self.read_hash => {
                text.parse::<XmpMeta>().map_err(sidecar_err)?
            }
            Ok(_) => return Err(PhotoError::SidecarConflict { path: self.path.clone() }),
            Err(e) if e.kind() == io::ErrorKind::NotFound && self.read_hash.is_none() => {
                XmpMeta::new().map_err(sidecar_err)?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(PhotoError::SidecarConflict { path: self.path.clone() });
            }
            Err(source) => return Err(PhotoError::Read { path: self.path.clone(), source }),
        };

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
