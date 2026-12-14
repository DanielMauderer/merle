use std::io;
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};

use xmp_toolkit::XmpMeta;

use crate::PhotoError;

#[derive(Debug, Clone, Default)]
pub struct MerleSidecarData {
    rating: u16,
}

#[derive(Debug, Clone, Default)]
pub struct MerleSidecar {
    path: PathBuf,
    read_hash: u64,
    data: MerleSidecarData,
}

impl MerleSidecar {
    pub fn new(path: &Path) -> Result<Self, PhotoError> {
        let sidecar_path = to_sidecar_path(path);
        let sidecar_err = |source| PhotoError::Sidecar { path: path.to_owned(), source };

        let (meta, read_hash) = match std::fs::read_to_string(&sidecar_path) {
            Ok(text) => {
                let mut s = DefaultHasher::new();
                text.hash(&mut s);
                (text.parse::<XmpMeta>().map_err(sidecar_err)?, s.finish())
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (XmpMeta::new().map_err(sidecar_err)?, 0),
            Err(source) => return Err(PhotoError::Read { path: sidecar_path, source }),
        };

        Ok(Self { path: sidecar_path, read_hash, data: meta})
    }

    pub fn update_data(data: MerleSidecarData) {}
}

fn to_sidecar_path(path: &Path) -> PathBuf {
    path.with_added_extension("xmp")
}
