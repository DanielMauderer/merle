use std::collections::HashSet;
use std::ffi::OsStr;
use std::fmt;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::thread;

use merle_photo::MerleImage;
use tracing::{info, warn};

use crate::LoaderError;
use crate::cache::MerleCache;
use crate::pool::{Decoder, JobQueue};

type Callback = Box<dyn Fn(Result<&MerleImage, LoaderError>) + Send>;

/// Folder navigation plus an LRU of decoded neighbours.
///
/// The shown image is decoded inline; neighbours are queued for a worker
/// pool. Run it behind a [`LoaderHandle`](crate::LoaderHandle).
pub struct MerleLoader {
    look_ahead_count: usize,
    workers: NonZeroUsize,
    files: Vec<PathBuf>,
    file_index: usize,
    cache: MerleCache,
    /// Prefetches that are queued or being decoded right now.
    in_flight: HashSet<PathBuf>,
    decode: Decoder,
    cb: Callback,
}

impl fmt::Debug for MerleLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MerleLoader")
            .field("files", &self.files.len())
            .field("file_index", &self.file_index)
            .field("workers", &self.workers)
            .field("in_flight", &self.in_flight.len())
            .finish_non_exhaustive()
    }
}

impl MerleLoader {
    /// Lists `base_dir` once and points at `name`. Does not decode anything
    /// yet; the first [`show`](Self::show) does.
    ///
    /// Uses one prefetch worker per core minus one (at least one); see
    /// [`with_workers`](Self::with_workers).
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
            workers: default_workers(),
            files,
            file_index,
            // look ahead in both direction plus 1 for ether direction and the current image
            cache: MerleCache::new(look_ahead_count * 2 + 3)?,
            in_flight: HashSet::new(),
            decode,
            cb: Box::new(cb),
        })
    }

    /// Sets how many prefetch decodes may run in parallel. Each one holds a
    /// full RGBA preview while it works.
    #[must_use]
    pub fn with_workers(mut self, workers: NonZeroUsize) -> Self {
        self.workers = workers;
        self
    }

    pub(crate) fn workers(&self) -> NonZeroUsize {
        self.workers
    }

    pub(crate) fn decoder(&self) -> Decoder {
        self.decode
    }

    /// Moves the cursor by `offset`, wrapping around the folder.
    pub(crate) fn step(&mut self, offset: isize) {
        self.file_index = self.index_at(offset);
    }

    /// Hands the current image to the callback, decoding it inline on a cache
    /// miss. It never waits on the pool: if a worker is already decoding the
    /// same file, that work is duplicated rather than awaited. Decode errors
    /// are passed on, since the user asked for this image.
    pub(crate) fn show(&mut self) {
        let path = &self.files[self.file_index];
        info!(path = %path.display(), "show");
        if let Some(image) = self.cache.get(path) {
            (self.cb)(Ok(image));
            return;
        }
        match (self.decode)(path) {
            Ok(image) => (self.cb)(Ok(self.cache.insert(path.clone(), image))),
            Err(err) => (self.cb)(Err(err)),
        }
    }

    /// Replaces the pending prefetch jobs with the uncached neighbours of the
    /// current image, nearest first. Jobs already running are left alone.
    pub(crate) fn schedule_prefetch(&mut self, queue: &JobQueue) {
        for stale in queue.drain() {
            self.in_flight.remove(&stale);
        }

        let current = &self.files[self.file_index];
        let mut jobs: Vec<PathBuf> = Vec::new();
        for offset in self.warm_order() {
            let path = &self.files[self.index_at(offset)];
            let skip = path == current
                || self.cache.contains(path)
                || self.in_flight.contains(path)
                || jobs.contains(path);
            if !skip {
                jobs.push(path.clone());
            }
        }

        self.in_flight.extend(jobs.iter().cloned());
        queue.extend(jobs);
    }

    /// Stores a finished prefetch. Failures are only logged and not cached,
    /// so they surface again if that image is shown.
    pub(crate) fn complete(&mut self, path: PathBuf, result: Result<MerleImage, LoaderError>) {
        self.in_flight.remove(&path);
        match result {
            Ok(image) => {
                info!(path = %path.display(), "prefetched");
                self.cache.insert(path, image);
            }
            Err(err) => warn!(path = %path.display(), %err, "prefetch failed"),
        }
    }

    /// Neighbour offsets to prefetch, nearest first: `+1, -1, +2, -2, …`.
    fn warm_order(&self) -> impl Iterator<Item = isize> + use<> {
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

fn default_workers() -> NonZeroUsize {
    thread::available_parallelism()
        .ok()
        .and_then(|n| NonZeroUsize::new(n.get() - 1))
        .unwrap_or(NonZeroUsize::MIN)
}

fn decode(path: &Path) -> Result<MerleImage, LoaderError> {
    info!(path = %path.display(), "decode");
    MerleImage::open(path).map(MerleImage::into_rgba8).map_err(|source| LoaderError::LoadImage {
        path: path.to_owned(),
        source: Box::new(source),
    })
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
    use std::cell::Cell;
    use std::sync::{Arc, Mutex};

    use super::*;

    thread_local! {
        static DECODES: Cell<usize> = const { Cell::new(0) };
    }

    /// Succeeds instantly and counts calls on the current thread.
    #[allow(clippy::unnecessary_wraps)] // must match `Decoder`
    fn counting_decode(_: &Path) -> Result<MerleImage, LoaderError> {
        DECODES.with(|d| d.set(d.get() + 1));
        Ok(MerleImage::default())
    }

    fn decodes() -> usize {
        DECODES.with(Cell::get)
    }

    fn p(i: usize) -> PathBuf {
        PathBuf::from(format!("{i}.cr2"))
    }

    fn loader(len: usize, index: usize) -> MerleLoader {
        MerleLoader {
            look_ahead_count: 2,
            workers: NonZeroUsize::MIN,
            files: (0..len).map(p).collect(),
            file_index: index,
            cache: MerleCache::new(7).expect("never happens"),
            in_flight: HashSet::new(),
            decode: counting_decode,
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
        l.decode = decode;
        let sink = Arc::clone(&shown);
        l.cb = Box::new(move |r| sink.lock().expect("poisoned").push(r.is_err()));
        l.show();
        // the file does not exist, so the user-visible request must fail loudly
        assert_eq!(*shown.lock().expect("poisoned"), [true]);
    }

    #[test]
    fn show_decodes_once_then_hits_cache() {
        let mut l = loader(3, 0);
        l.show();
        l.show();
        assert_eq!(decodes(), 1);
    }

    #[test]
    fn prefetched_image_is_shown_without_decoding() {
        let mut l = loader(5, 0);
        l.complete(p(1), Ok(MerleImage::default()));
        l.step(1);
        l.show();
        assert_eq!(decodes(), 0);
    }

    #[test]
    fn schedule_queues_neighbours_nearest_first() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        l.schedule_prefetch(&q);
        assert_eq!(q.drain(), [p(1), p(4), p(2), p(3)]);
    }

    #[test]
    fn reschedule_drops_stale_and_skips_running_and_cached() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        l.schedule_prefetch(&q); // queued: 1, 4, 2, 3
        let running = q.pop().expect("job"); // a worker takes 1
        assert_eq!(running, p(1));
        l.complete(p(4), Ok(MerleImage::default())); // 4 is now cached

        l.step(1);
        l.schedule_prefetch(&q);

        // neighbours of 1 are 2, 0, 3, 4: 1 is current and running, 4 cached
        assert_eq!(q.drain(), [p(2), p(0), p(3)]);
        assert!(l.in_flight.contains(&p(1)));
    }

    #[test]
    fn small_folder_does_not_queue_current_or_duplicates() {
        let q = JobQueue::default();
        let mut l = loader(2, 0);
        l.schedule_prefetch(&q);
        assert_eq!(q.drain(), [p(1)]);
    }
}
