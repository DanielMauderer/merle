use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use merle_photo::MerleImage;
use tracing::{info, warn};

use crate::LoaderError;
use crate::cache::MerleCache;

type Callback = Box<dyn Fn(Result<&MerleImage, LoaderError>) + Send>;

/// Folder navigation plus an LRU of decoded neighbours.
///
/// All methods decode synchronously; run it behind a
/// [`LoaderHandle`](crate::LoaderHandle) to keep the caller unblocked.
pub struct MerleLoader {
    look_ahead_count: usize,
    files: Vec<PathBuf>,
    file_index: usize,
    cache: MerleCache,
    cb: Callback,
}

impl fmt::Debug for MerleLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MerleLoader")
            .field("files", &self.files.len())
            .field("file_index", &self.file_index)
            .finish_non_exhaustive()
    }
}

impl MerleLoader {
    /// Lists `base_dir` once and points at `name`. Does not decode anything
    /// yet; the first [`show`](Self::show) does.
    pub fn new_start_image(
        look_ahead_count: usize,
        base_dir: &Path,
        name: &OsStr,
        cb: impl Fn(Result<&MerleImage, LoaderError>) + Send + 'static,
    ) -> Result<Self, LoaderError> {
        let files = entries(base_dir)?;
        let path = base_dir.join(name);
        let file_index =
            files.iter().position(|f| *f == path).ok_or(LoaderError::NotInDirectory { path })?;
        Ok(Self {
            look_ahead_count,
            files,
            file_index,
            // look ahead in both direction plus 1 for ether direction and the current image
            cache: MerleCache::new(look_ahead_count * 2 + 3),
            cb: Box::new(cb),
        })
    }

    /// Moves the cursor by `offset`, wrapping around the folder.
    pub fn step(&mut self, offset: isize) {
        self.file_index = self.index_at(offset);
    }

    /// Decodes (or fetches from cache) the current image and hands it to the
    /// callback. Decode errors are passed on, since the user asked for it.
    pub fn show(&mut self) {
        let path = &self.files[self.file_index];
        info!(path = %path.display(), "show");
        match self.cache.request(path) {
            Ok(image) => (self.cb)(Ok(image)),
            Err(err) => (self.cb)(Err(err)),
        }
    }

    /// Decodes the image at `offset` into the cache. Failures are only logged
    /// and not cached, so they surface again if that image is shown.
    pub fn warm(&mut self, offset: isize) {
        let path = &self.files[self.index_at(offset)];
        info!(path = %path.display(), offset, "warm");
        if let Err(err) = self.cache.request(path) {
            warn!(path = %path.display(), %err, "prefetch failed");
        }
    }

    /// Neighbour offsets to prefetch, nearest first: `+1, -1, +2, -2, …`.
    pub fn warm_order(&self) -> impl Iterator<Item = isize> + use<> {
        let n = isize::try_from(self.look_ahead_count).unwrap_or(isize::MAX);
        (1..=n).flat_map(|d| [d, -d])
    }

    fn index_at(&self, offset: isize) -> usize {
        // A Vec never holds more than isize::MAX elements, so these casts are lossless.
        #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
        {
            let len = self.files.len() as isize;
            (self.file_index as isize + offset % len).rem_euclid(len) as usize
        }
    }
}

fn entries(base_dir: &Path) -> Result<Vec<PathBuf>, LoaderError> {
    let read_dir = std::fs::read_dir(base_dir)
        .map_err(|source| LoaderError::ReadDir { path: base_dir.to_owned(), source })?;
    let mut files: Vec<PathBuf> = read_dir
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_raw(p))
        .collect();
    files.sort();
    Ok(files)
}

fn is_raw(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cr2") || e.eq_ignore_ascii_case("cr3"))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    fn loader(len: usize, index: usize) -> MerleLoader {
        MerleLoader {
            look_ahead_count: 2,
            files: (0..len).map(|i| PathBuf::from(format!("{i}.cr2"))).collect(),
            file_index: index,
            cache: MerleCache::new(7),
            cb: Box::new(|_| {}),
        }
    }

    #[test]
    fn index_wraps_both_ways() {
        let l = loader(5, 0);
        assert_eq!(l.index_at(1), 1);
        assert_eq!(l.index_at(-1), 4);
        assert_eq!(l.index_at(-6), 4);
        let l = loader(5, 4);
        assert_eq!(l.index_at(1), 0);
        assert_eq!(l.index_at(12), 1);
    }

    #[test]
    fn warm_order_is_nearest_first() {
        assert_eq!(loader(5, 0).warm_order().collect::<Vec<_>>(), [1, -1, 2, -2]);
    }

    #[test]
    fn show_reports_decode_error() {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let mut l = loader(3, 1);
        let sink = Arc::clone(&shown);
        l.cb = Box::new(move |r| sink.lock().expect("poisoned").push(r.is_err()));
        l.show();
        // the file does not exist, so the user-visible request must fail loudly
        assert_eq!(*shown.lock().expect("poisoned"), [true]);
    }
}
