use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use iced::futures::channel::oneshot;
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
    /// Lists and copies the photos on a dedicated thread.
    ///
    /// Dropping the returned future (e.g. by aborting its task) sets a cancel
    /// flag that the copy checks between files.
    pub(crate) async fn create(info: NewSessionInfo) -> Result<Self, LoaderError> {
        let cancel = Arc::new(AtomicBool::new(false));
        let _cancel_on_drop = CancelOnDrop(Arc::clone(&cancel));
        let (sender, receiver) = oneshot::channel();
        thread::Builder::new()
            .name("merle-session".into())
            .spawn(move || {
                // The receiver is gone if the task was aborted; nobody waits.
                let _ = sender.send(Self::try_new(info, &cancel));
            })
            .map_err(LoaderError::Spawn)?;
        // A dropped sender means the thread panicked.
        receiver.await.unwrap_or(Err(LoaderError::Unknown))
    }

    fn try_new(info: NewSessionInfo, cancel: &AtomicBool) -> Result<Self, LoaderError> {
        let images = merle_loader::MerleDirectoryLoader::new(&info.origin_dir).entities()?;
        let images = copy_images(&info.origin_dir, &info.destination_dir, images, &|| {
            cancel.load(Ordering::Relaxed)
        })?;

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

/// Sets the flag when dropped, so an aborted task stops its copy thread.
#[derive(Debug)]
struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Copies `images` from `origin` into `destination` and returns them under
/// their names in `destination`.
///
/// - `destination` must already exist.
/// - If both resolve to the same directory nothing is copied (copying a file
///   onto itself would truncate it).
/// - A destination file of the same size counts as this photo and is left
///   untouched. A different file with that name makes the copy go to
///   `name-1.ext`, `name-2.ext`, …; the first of those that is missing or of
///   the same size is used.
/// - A photo's `<photo>.<ext>.xmp` sidecar is copied along under the new name,
///   unless the destination already has one.
/// - `is_cancelled` is checked between files and ends the copy with
///   [`LoaderError::Cancelled`].
fn copy_images(
    origin: &Path,
    destination: &Path,
    images: Vec<DirectoryEntity>,
    is_cancelled: &dyn Fn() -> bool,
) -> Result<Vec<DirectoryEntity>, LoaderError> {
    if !destination.is_dir() {
        return Err(LoaderError::MissingDirectory { path: destination.to_path_buf() });
    }
    let canonical = |path: &Path| {
        path.canonicalize()
            .map_err(|source| LoaderError::ReadDir { path: path.to_path_buf(), source })
    };
    if canonical(origin)? == canonical(destination)? {
        return Ok(images);
    }

    let mut claimed = HashSet::new();
    let mut copied = Vec::with_capacity(images.len());
    for image in images {
        if is_cancelled() {
            return Err(LoaderError::Cancelled);
        }
        let name = copy_image(origin, destination, &image.name, &claimed)?;
        claimed.insert(name.clone());
        copied.push(DirectoryEntity { name });
    }
    Ok(copied)
}

/// Copies one photo (and its sidecar) and returns its name in `destination`.
/// Names in `claimed` are already taken by other photos of this copy.
fn copy_image(
    origin: &Path,
    destination: &Path,
    name: &OsStr,
    claimed: &HashSet<OsString>,
) -> Result<OsString, LoaderError> {
    let from = origin.join(name);
    let copy_err = |to: PathBuf| {
        let from = from.clone();
        move |source| LoaderError::Copy { from, to, source }
    };
    let size = fs::metadata(&from).map_err(copy_err(destination.join(name)))?.len();

    let mut attempt = 0;
    loop {
        let candidate = numbered_name(name, attempt);
        attempt += 1;
        if claimed.contains(&candidate) {
            continue;
        }
        let to = destination.join(&candidate);
        match fs::metadata(&to) {
            Ok(meta) if meta.is_file() && meta.len() == size => return Ok(candidate),
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                // Sidecar first: should the photo copy fail, a retry still
                // finds the sidecar instead of skipping a photo without one.
                let sidecar_from = origin.join(sidecar_name(name));
                let sidecar = sidecar_name(&candidate);
                let sidecar_to = destination.join(&sidecar);
                let sidecar_exists = sidecar_to.try_exists().map_err(copy_err(sidecar_to))?;
                if sidecar_from.is_file() && !sidecar_exists {
                    copy_atomic(&sidecar_from, destination, &sidecar)?;
                }
                copy_atomic(&from, destination, &candidate)?;
                return Ok(candidate);
            }
            Err(source) => return Err(copy_err(to)(source)),
        }
    }
}

/// `name` for `attempt` 0, then `stem-1.ext`, `stem-2.ext`, …
fn numbered_name(name: &OsStr, attempt: u32) -> OsString {
    if attempt == 0 {
        return name.to_owned();
    }
    let path = Path::new(name);
    let mut numbered = path.file_stem().unwrap_or(name).to_owned();
    numbered.push(format!("-{attempt}"));
    if let Some(extension) = path.extension() {
        numbered.push(".");
        numbered.push(extension);
    }
    numbered
}

/// The sidecar of photo `name`: `<photo>.<ext>.xmp`, as in
/// `merle-cull`'s `sidecar.rs`.
fn sidecar_name(name: &OsStr) -> OsString {
    let mut sidecar = name.to_owned();
    sidecar.push(".xmp");
    sidecar
}

/// Copies `from` to `destination/name` via a hidden `.<name>.partial` file, so
/// `name` is either missing or complete. The temporary name has no photo
/// extension, so a leftover never shows up in a listing.
fn copy_atomic(from: &Path, destination: &Path, name: &OsStr) -> Result<(), LoaderError> {
    let to = destination.join(name);
    let mut partial = OsString::from(".");
    partial.push(name);
    partial.push(".partial");
    let partial = destination.join(partial);

    fs::copy(from, &partial).and_then(|_| fs::rename(&partial, &to)).map_err(|source| {
        let _ = fs::remove_file(&partial);
        LoaderError::Copy { from: from.to_path_buf(), to, source }
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("merle-app-session-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create scratch dir");
        dir
    }

    fn entities(names: &[&str]) -> Vec<DirectoryEntity> {
        names.iter().map(|name| DirectoryEntity { name: name.into() }).collect()
    }

    fn names(images: &[DirectoryEntity]) -> Vec<&OsStr> {
        images.iter().map(|image| image.name.as_os_str()).collect()
    }

    fn copy(origin: &Path, dest: &Path, images: &[&str]) -> Vec<DirectoryEntity> {
        copy_images(origin, dest, entities(images), &|| false).expect("copy images")
    }

    /// Every file in `dir`, sorted; also checks no `.partial` file is left.
    fn listing(dir: &Path) -> Vec<OsString> {
        let mut files: Vec<_> = fs::read_dir(dir)
            .expect("read scratch dir")
            .map(|entry| entry.expect("read scratch entry").file_name())
            .collect();
        files.sort();
        assert!(
            !files.iter().any(|file| file.to_string_lossy().ends_with(".partial")),
            "partial file left in {files:?}"
        );
        files
    }

    #[test]
    fn copies_missing_and_skips_existing() {
        let origin = scratch("copy-origin");
        let dest = scratch("copy-dest");
        fs::write(origin.join("a.cr2"), b"a").expect("write fixture");
        fs::write(origin.join("b.cr2"), b"b").expect("write fixture");
        fs::write(dest.join("b.cr2"), b"k").expect("write fixture");

        let copied = copy(&origin, &dest, &["a.cr2", "b.cr2"]);

        assert_eq!(names(&copied), ["a.cr2", "b.cr2"]);
        assert_eq!(fs::read(dest.join("a.cr2")).expect("read copied file"), b"a");
        assert_eq!(fs::read(dest.join("b.cr2")).expect("read copied file"), b"k");
        assert_eq!(listing(&dest), ["a.cr2", "b.cr2"]);
    }

    #[test]
    fn renames_on_clash() {
        let origin = scratch("clash-origin");
        let dest = scratch("clash-dest");
        fs::write(origin.join("a.cr2"), b"new").expect("write fixture");
        fs::write(dest.join("a.cr2"), b"other").expect("write fixture");

        let copied = copy(&origin, &dest, &["a.cr2"]);

        assert_eq!(names(&copied), ["a-1.cr2"]);
        assert_eq!(fs::read(dest.join("a.cr2")).expect("read existing file"), b"other");
        assert_eq!(fs::read(dest.join("a-1.cr2")).expect("read copied file"), b"new");
        assert_eq!(listing(&dest), ["a-1.cr2", "a.cr2"]);
    }

    #[test]
    fn follows_the_rename_chain() {
        let origin = scratch("chain-origin");
        let dest = scratch("chain-dest");
        fs::write(origin.join("a.cr2"), b"new").expect("write fixture");
        fs::write(dest.join("a.cr2"), b"other").expect("write fixture");
        fs::write(dest.join("a-1.cr2"), b"new").expect("write fixture");

        let copied = copy(&origin, &dest, &["a.cr2"]);

        assert_eq!(names(&copied), ["a-1.cr2"]);
        assert_eq!(listing(&dest), ["a-1.cr2", "a.cr2"]);
    }

    #[test]
    fn retry_is_idempotent() {
        let origin = scratch("retry-origin");
        let dest = scratch("retry-dest");
        fs::write(origin.join("a.cr2"), b"new").expect("write fixture");
        fs::write(origin.join("b.cr2"), b"b").expect("write fixture");
        fs::write(dest.join("a.cr2"), b"other").expect("write fixture");

        let first = copy(&origin, &dest, &["a.cr2", "b.cr2"]);
        let after_first = listing(&dest);
        let second = copy(&origin, &dest, &["a.cr2", "b.cr2"]);

        assert_eq!(names(&first), ["a-1.cr2", "b.cr2"]);
        assert_eq!(names(&second), names(&first));
        assert_eq!(listing(&dest), after_first);
    }

    #[test]
    fn truncated_copy_is_not_complete() {
        let origin = scratch("truncated-origin");
        let dest = scratch("truncated-dest");
        fs::write(origin.join("a.cr2"), b"complete").expect("write fixture");
        fs::write(dest.join("a.cr2"), b"comp").expect("write fixture");

        let copied = copy(&origin, &dest, &["a.cr2"]);

        assert_eq!(names(&copied), ["a-1.cr2"]);
        assert_eq!(fs::read(dest.join("a-1.cr2")).expect("read copied file"), b"complete");
    }

    #[test]
    fn photos_never_share_a_destination() {
        let origin = scratch("share-origin");
        let dest = scratch("share-dest");
        fs::write(origin.join("a.cr2"), b"aa").expect("write fixture");
        fs::write(origin.join("a-1.cr2"), b"bb").expect("write fixture");
        fs::write(dest.join("a.cr2"), b"other").expect("write fixture");

        let copied = copy(&origin, &dest, &["a.cr2", "a-1.cr2"]);

        assert_eq!(names(&copied), ["a-1.cr2", "a-1-1.cr2"]);
        assert_eq!(fs::read(dest.join("a-1.cr2")).expect("read copied file"), b"aa");
        assert_eq!(fs::read(dest.join("a-1-1.cr2")).expect("read copied file"), b"bb");
    }

    #[test]
    fn sidecar_follows_the_renamed_photo() {
        let origin = scratch("sidecar-origin");
        let dest = scratch("sidecar-dest");
        fs::write(origin.join("a.cr2"), b"new").expect("write fixture");
        fs::write(origin.join("a.cr2.xmp"), b"rating").expect("write fixture");
        fs::write(dest.join("a.cr2"), b"other").expect("write fixture");

        copy(&origin, &dest, &["a.cr2"]);

        assert_eq!(fs::read(dest.join("a-1.cr2.xmp")).expect("read copied sidecar"), b"rating");
        assert_eq!(listing(&dest), ["a-1.cr2", "a-1.cr2.xmp", "a.cr2"]);
    }

    #[test]
    fn destination_owns_the_copied_sidecar() {
        let origin = scratch("owned-origin");
        let dest = scratch("owned-dest");
        fs::write(origin.join("a.cr2"), b"a").expect("write fixture");
        fs::write(origin.join("a.cr2.xmp"), b"origin").expect("write fixture");

        copy(&origin, &dest, &["a.cr2"]);
        fs::write(dest.join("a.cr2.xmp"), b"culled").expect("write fixture");
        copy(&origin, &dest, &["a.cr2"]);

        assert_eq!(fs::read(dest.join("a.cr2.xmp")).expect("read sidecar"), b"culled");
    }

    #[test]
    fn cancel_stops_between_files() {
        let origin = scratch("cancel-origin");
        let dest = scratch("cancel-dest");
        fs::write(origin.join("a.cr2"), b"a").expect("write fixture");
        fs::write(origin.join("b.cr2"), b"b").expect("write fixture");
        let checks = Cell::new(0);
        let is_cancelled = || {
            checks.set(checks.get() + 1);
            checks.get() > 1
        };

        let err = copy_images(&origin, &dest, entities(&["a.cr2", "b.cr2"]), &is_cancelled)
            .expect_err("copy is cancelled");

        assert!(matches!(err, LoaderError::Cancelled));
        assert_eq!(listing(&dest), ["a.cr2"]);
    }

    #[test]
    fn dropping_the_guard_cancels() {
        let cancel = Arc::new(AtomicBool::new(false));

        drop(CancelOnDrop(Arc::clone(&cancel)));

        assert!(cancel.load(Ordering::Relaxed));
    }

    #[test]
    fn failed_copy_leaves_no_partial_file() {
        let origin = scratch("failed-origin");
        let dest = scratch("failed-dest");
        fs::write(origin.join("a.cr2"), b"a").expect("write fixture");
        // A non-empty directory in the way makes the final rename fail.
        fs::create_dir_all(dest.join("a.cr2").join("blocker")).expect("create fixture dir");

        let err = copy_atomic(&origin.join("a.cr2"), &dest, OsStr::new("a.cr2"))
            .expect_err("rename onto a directory fails");

        assert!(matches!(err, LoaderError::Copy { .. }));
        assert_eq!(listing(&dest), ["a.cr2"]);
    }

    #[test]
    fn in_place_leaves_source_intact() {
        let dir = scratch("in-place");
        fs::write(dir.join("a.cr2"), b"raw").expect("write fixture");

        let copied = copy(&dir, &dir.join("."), &["a.cr2"]);

        assert_eq!(names(&copied), ["a.cr2"]);
        assert_eq!(fs::read(dir.join("a.cr2")).expect("read copied file"), b"raw");
    }

    #[test]
    fn missing_destination_is_an_error() {
        let origin = scratch("missing-origin");
        let dest = origin.join("does-not-exist");

        let err =
            copy_images(&origin, &dest, Vec::new(), &|| false).expect_err("destination is missing");

        assert!(matches!(err, LoaderError::MissingDirectory { path } if path == dest));
    }
}
