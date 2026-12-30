// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The one definition of "the photos in a folder", shared by the session
//! listing and prev/next navigation so both always agree.
use std::path::{Path, PathBuf};

use merle_photo::PhotoKind;

use crate::LoaderError;

/// Supported photo files directly inside `dir`, sorted by path.
pub(crate) fn photo_paths(dir: &Path) -> Result<Vec<PathBuf>, LoaderError> {
    let read_dir = std::fs::read_dir(dir)
        .map_err(|source| LoaderError::ReadDir { path: dir.to_owned(), source })?;
    let mut files: Vec<PathBuf> = read_dir
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && PhotoKind::from_path(p).is_some())
        .collect();
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn lists_only_photo_files_sorted() {
        let dir = std::env::temp_dir().join(format!("merle-loader-listing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub.cr2")).expect("create fixture dir");
        for name in ["b.jpg", "a.CR2", "notes.txt", "c.nef"] {
            fs::write(dir.join(name), b"").expect("write fixture");
        }

        let files = photo_paths(&dir);
        let _ = fs::remove_dir_all(&dir);

        let names: Vec<_> = files
            .expect("listing")
            .iter()
            .map(|p| p.file_name().expect("file name").to_owned())
            .collect();
        assert_eq!(names, ["a.CR2", "b.jpg", "c.nef"]);
    }

    #[test]
    fn missing_dir_is_read_dir_error() {
        let dir = std::env::temp_dir().join("merle-loader-listing-does-not-exist");
        assert!(matches!(photo_paths(&dir), Err(LoaderError::ReadDir { path, .. }) if path == dir));
    }
}
