use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use merle_loader::{DirectoryEntity, LoaderError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewSessionInfo {
    pub(crate) origin_dir: PathBuf,
    pub(crate) destination_dir: PathBuf,
    pub(crate) max_burst_offset: Duration,
}

#[derive(Debug)]
pub(crate) struct Session {
    working_dir: PathBuf,
    max_burst_offset: Duration,
    #[expect(dead_code, reason = "first shown by the thumbnail grid")]
    images: Vec<DirectoryEntity>,
}

impl Session {
    pub(crate) fn try_new(info: NewSessionInfo) -> Result<Self, LoaderError> {
        let images = merle_loader::MerleDirectoryLoader::new(&info.origin_dir).entities()?;
        copy_images(&info.origin_dir, &info.destination_dir, &images)?;

        Ok(Self {
            working_dir: info.destination_dir,
            max_burst_offset: info.max_burst_offset,
            images,
        })
    }

    pub(crate) fn working_dir(&self) -> &Path {
        &self.working_dir
    }

    pub(crate) fn max_burst_offset(&self) -> Duration {
        self.max_burst_offset
    }

    #[expect(dead_code, reason = "first shown by the thumbnail grid")]
    pub(crate) fn images(&self) -> impl Iterator<Item = &DirectoryEntity> {
        self.images.iter()
    }
}

/// Copies `images` from `origin` into `destination`.
///
/// - `destination` must already exist.
/// - If both resolve to the same directory nothing is copied (copying a file
///   onto itself would truncate it).
/// - Files already present in `destination` are left untouched.
fn copy_images(
    origin: &Path,
    destination: &Path,
    images: &[DirectoryEntity],
) -> Result<(), LoaderError> {
    if !destination.is_dir() {
        return Err(LoaderError::MissingDirectory { path: destination.to_path_buf() });
    }
    let canonical = |path: &Path| {
        path.canonicalize()
            .map_err(|source| LoaderError::ReadDir { path: path.to_path_buf(), source })
    };
    if canonical(origin)? == canonical(destination)? {
        return Ok(());
    }

    for image in images {
        let from = origin.join(&image.name);
        let to = destination.join(&image.name);
        let copy_err = |source| LoaderError::Copy { from: from.clone(), to: to.clone(), source };

        if to.try_exists().map_err(copy_err)? {
            continue;
        }
        std::fs::copy(&from, &to).map_err(copy_err)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("merle-app-session-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create scratch dir");
        dir
    }

    fn entity(name: &str) -> DirectoryEntity {
        DirectoryEntity { name: name.into() }
    }

    #[test]
    fn copies_missing_and_skips_existing() {
        let origin = scratch("copy-origin");
        let dest = scratch("copy-dest");
        fs::write(origin.join("a.cr2"), b"a").expect("write fixture");
        fs::write(origin.join("b.cr2"), b"b").expect("write fixture");
        fs::write(dest.join("b.cr2"), b"keep").expect("write fixture");

        copy_images(&origin, &dest, &[entity("a.cr2"), entity("b.cr2")]).expect("copy images");

        assert_eq!(fs::read(dest.join("a.cr2")).expect("read copied file"), b"a");
        assert_eq!(fs::read(dest.join("b.cr2")).expect("read copied file"), b"keep");
    }

    #[test]
    fn in_place_leaves_source_intact() {
        let dir = scratch("in-place");
        fs::write(dir.join("a.cr2"), b"raw").expect("write fixture");

        copy_images(&dir, &dir.join("."), &[entity("a.cr2")]).expect("copy images");

        assert_eq!(fs::read(dir.join("a.cr2")).expect("read copied file"), b"raw");
    }

    #[test]
    fn missing_destination_is_an_error() {
        let origin = scratch("missing-origin");
        let dest = origin.join("does-not-exist");

        let err = copy_images(&origin, &dest, &[]).expect_err("destination is missing");

        assert!(matches!(err, LoaderError::MissingDirectory { path } if path == dest));
    }
}
