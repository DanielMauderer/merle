use std::collections::HashSet;
use std::ffi::OsStr;
use std::fmt;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use merle_photo::MerleImage;
use tracing::{debug, info, warn};

use crate::LoaderError;
use crate::cache::MerleCache;
use crate::pool::{self, Decoder, JobQueue};

type Callback = Box<dyn Fn(Result<Arc<MerleImage>, LoaderError>) + Send>;

/// Folder navigation plus an LRU of decoded neighbours.
///
/// The shown image is decoded inline; neighbours are queued for a worker
/// pool. Run it behind a [`LoaderHandle`](crate::LoaderHandle).
pub struct MerleLoader {
    look_ahead_count: usize,
    workers: NonZeroUsize,
    files: Vec<PathBuf>,
    file_index: usize,
    /// Sign of the last step; prefetching favours this side.
    direction: isize,
    cache: MerleCache,
    /// Prefetches that are queued or being decoded right now.
    in_flight: HashSet<PathBuf>,
    /// The shown image, while a worker is still decoding it.
    awaiting: Option<PathBuf>,
    /// Cleared once every worker is gone; then everything decodes inline.
    prefetching: bool,
    decode: Decoder,
    cb: Callback,
}

impl fmt::Debug for MerleLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MerleLoader")
            .field("files", &self.files.len())
            .field("file_index", &self.file_index)
            .field("direction", &self.direction)
            .field("workers", &self.workers)
            .field("in_flight", &self.in_flight.len())
            .field("awaiting", &self.awaiting)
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
        cb: impl Fn(Result<Arc<MerleImage>, LoaderError>) + Send + 'static,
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
            direction: 1,
            cache: MerleCache::new(cache_capacity(look_ahead_count)),
            in_flight: HashSet::new(),
            awaiting: None,
            prefetching: true,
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
        if offset != 0 {
            self.direction = offset.signum();
        }
        self.file_index = self.index_at(offset);
    }

    /// Hands the current image to the callback. On a cache miss it waits for
    /// the worker already decoding it (see [`complete`](Self::complete)), or
    /// decodes inline if none is. Decode errors are passed on, since the user
    /// asked for this image.
    pub(crate) fn show(&mut self) {
        self.awaiting = None;
        let path = &self.files[self.file_index];
        info!(path = %path.display(), "show");
        if let Some(image) = self.cache.get(path) {
            (self.cb)(Ok(image));
            return;
        }
        if self.in_flight.contains(path) {
            debug!(path = %path.display(), "waiting for prefetch");
            self.awaiting = Some(path.clone());
            return;
        }
        let result = pool::decode_guarded(self.decode, path, all_cores())
            .map(|image| self.cache.insert(path.clone(), image));
        (self.cb)(result);
    }

    /// Refreshes the window in the LRU and replaces the pending prefetch
    /// jobs with its uncached images, highest priority first. Jobs already
    /// running are left alone.
    pub(crate) fn schedule_prefetch(&mut self, queue: &JobQueue) {
        for stale in queue.drain() {
            self.in_flight.remove(&stale);
        }

        let order = self.warm_order();
        // Touch lowest priority first, so the window always outranks every
        // image outside it: eviction then only hits the buffer, oldest first,
        // and the images just left behind survive a step back.
        for &offset in order.iter().rev() {
            let i = self.index_at(offset);
            self.cache.promote(&self.files[i]);
        }

        if !self.prefetching {
            return;
        }
        let current = &self.files[self.file_index];
        let mut jobs: Vec<PathBuf> = Vec::new();
        for offset in order {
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

    /// Stores a finished prefetch and shows it if the user is waiting on it.
    /// A prefetch the cursor has since jumped away from is stored least
    /// recently used, so it can never evict an image of the current window.
    /// Failures are only logged and not cached, so they surface again if that
    /// image is shown.
    pub(crate) fn complete(&mut self, path: PathBuf, result: Result<MerleImage, LoaderError>) {
        self.in_flight.remove(&path);
        let awaited = self.awaiting.as_ref() == Some(&path);
        if awaited {
            self.awaiting = None;
        }
        match result {
            Ok(image) => {
                let image = if awaited || self.in_window(&path) {
                    info!(path = %path.display(), "prefetched");
                    self.cache.insert(path, image)
                } else {
                    debug!(path = %path.display(), "prefetched outside window");
                    self.cache.insert_demoted(&path, image)
                };
                if awaited {
                    (self.cb)(Ok(image));
                }
            }
            Err(err) if awaited => (self.cb)(Err(err)),
            Err(err) => warn!(path = %path.display(), %err, "prefetch failed"),
        }
    }

    /// Every worker is gone: stop prefetching and decode a shown image that
    /// was waiting on one.
    pub(crate) fn prefetch_lost(&mut self) {
        self.prefetching = false;
        self.in_flight.clear();
        if self.awaiting.is_some() {
            self.show();
        }
    }

    /// Neighbour offsets to prefetch, highest priority first. Two ahead for
    /// every one behind, relative to the last step: `+1, +2, -1, +3, +4, -2, …`.
    fn warm_order(&self) -> Vec<isize> {
        let n = isize::try_from(self.look_ahead_count).unwrap_or(isize::MAX);
        let ahead = self.direction;
        let mut ranked: Vec<(isize, isize)> =
            (1..=n).flat_map(|d| [(d, ahead * d), (d.saturating_mul(2), -ahead * d)]).collect();
        // On equal rank the image ahead goes first.
        ranked.sort_by_key(|&(rank, offset)| (rank, offset.signum() != ahead));
        ranked.into_iter().map(|(_, offset)| offset).collect()
    }

    /// Whether `path` is the current image or one of its prefetch neighbours.
    fn in_window(&self, path: &Path) -> bool {
        self.files[self.file_index] == path
            || self.warm_order().into_iter().any(|offset| self.files[self.index_at(offset)] == path)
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

/// The current image and `look_ahead_count` on each side, plus two slots of
/// buffer for images just left behind when going back and forth.
fn cache_capacity(look_ahead_count: usize) -> NonZeroUsize {
    NonZeroUsize::MIN.saturating_add(look_ahead_count.saturating_mul(2).saturating_add(2))
}

/// Every core: the budget of the inline decode the user is waiting on.
fn all_cores() -> NonZeroUsize {
    thread::available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

/// One prefetch worker per core, leaving one for the loader thread.
fn default_workers() -> NonZeroUsize {
    NonZeroUsize::new(all_cores().get() - 1).unwrap_or(NonZeroUsize::MIN)
}

fn decode(path: &Path, threads: NonZeroUsize) -> Result<MerleImage, LoaderError> {
    info!(path = %path.display(), "decode");
    MerleImage::open(path).map(|image| image.into_rgba8(threads)).map_err(|source| {
        LoaderError::LoadImage { path: path.to_owned(), source: Box::new(source) }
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
    use std::sync::Mutex;

    use super::*;

    thread_local! {
        static DECODES: Cell<usize> = const { Cell::new(0) };
    }

    /// Succeeds instantly and counts calls on the current thread.
    #[allow(clippy::unnecessary_wraps)] // must match `Decoder`
    fn counting_decode(_: &Path, _: NonZeroUsize) -> Result<MerleImage, LoaderError> {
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
            direction: 1,
            cache: MerleCache::new(cache_capacity(2)),
            in_flight: HashSet::new(),
            awaiting: None,
            prefetching: true,
            decode: counting_decode,
            cb: Box::new(|_| {}),
        }
    }

    /// Records whether each callback got an image (`true`) or an error.
    fn record(l: &mut MerleLoader) -> Arc<Mutex<Vec<bool>>> {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&shown);
        l.cb = Box::new(move |r| sink.lock().expect("poisoned").push(r.is_ok()));
        shown
    }

    /// One navigation as the loader thread does it, then every queued job
    /// "decoded" by workers. Returns how many jobs were queued.
    fn navigate(l: &mut MerleLoader, q: &JobQueue, offset: isize) -> usize {
        l.step(offset);
        l.schedule_prefetch(q);
        l.show();
        let jobs = q.drain();
        let queued = jobs.len();
        for job in jobs {
            l.complete(job, Ok(MerleImage::default()));
        }
        queued
    }

    fn window(l: &MerleLoader) -> Vec<PathBuf> {
        l.warm_order().into_iter().map(|o| l.files[l.index_at(o)].clone()).collect()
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
    fn warm_order_favours_direction_of_travel() {
        let mut l = loader(20, 10);
        l.look_ahead_count = 3;
        assert_eq!(l.warm_order(), [1, 2, -1, 3, -2, -3]);
        l.step(-1);
        assert_eq!(l.warm_order(), [-1, -2, 1, -3, 2, 3]);
    }

    #[test]
    fn show_reports_decode_error() {
        let mut l = loader(3, 1);
        l.decode = decode;
        let shown = record(&mut l);
        l.show();
        // the file does not exist, so the user-visible request must fail loudly
        assert_eq!(*shown.lock().expect("poisoned"), [false]);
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
    fn show_waits_for_running_prefetch() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        let shown = record(&mut l);
        l.schedule_prefetch(&q);
        assert_eq!(q.pop(), Some(p(1))); // a worker takes 1

        l.step(1);
        l.schedule_prefetch(&q);
        l.show();
        assert!(shown.lock().expect("poisoned").is_empty(), "must wait, not decode");

        l.complete(p(1), Ok(MerleImage::default()));
        assert_eq!(*shown.lock().expect("poisoned"), [true]);
        assert_eq!(decodes(), 0);
    }

    #[test]
    fn awaited_prefetch_failure_is_reported() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        let shown = record(&mut l);
        l.schedule_prefetch(&q);
        q.pop();
        l.step(1);
        l.schedule_prefetch(&q);
        l.show();
        l.complete(p(1), Err(LoaderError::DecodePanic { path: p(1) }));
        assert_eq!(*shown.lock().expect("poisoned"), [false]);
    }

    #[test]
    fn stepping_away_stops_waiting() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        let shown = record(&mut l);
        l.schedule_prefetch(&q);
        q.pop(); // 1 is running
        l.step(1);
        l.schedule_prefetch(&q);
        l.show(); // waits on 1
        l.step(1);
        l.schedule_prefetch(&q);
        l.show(); // 2 was only queued, so it is decoded inline
        l.complete(p(1), Ok(MerleImage::default()));
        assert_eq!(*shown.lock().expect("poisoned"), [true], "1 must not be shown late");
    }

    #[test]
    fn lost_workers_release_a_waiting_show() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        let shown = record(&mut l);
        l.schedule_prefetch(&q);
        q.pop();
        l.step(1);
        l.schedule_prefetch(&q);
        l.show();
        l.prefetch_lost();
        assert_eq!(*shown.lock().expect("poisoned"), [true]);
        l.step(1);
        l.schedule_prefetch(&q);
        assert!(q.drain().is_empty(), "nothing may be queued without workers");
    }

    #[test]
    fn window_stays_cached_while_walking() {
        let q = JobQueue::default();
        let mut l = loader(20, 0);
        l.show();
        let mut queued = navigate(&mut l, &q, 0);
        for _ in 0..12 {
            queued += navigate(&mut l, &q, 1);
            for path in window(&l) {
                assert!(l.cache.contains(&path), "{} evicted", path.display());
            }
        }
        // 0 decoded inline, then 18..=19 and 1..=14 each exactly once
        assert_eq!(queued, 16);
    }

    #[test]
    fn stale_prefetches_do_not_evict_window_after_jump() {
        let q = JobQueue::default();
        let mut l = loader(20, 0);
        l.show();
        navigate(&mut l, &q, 0);
        // a coalesced jump, then the old window's decodes finish late
        navigate(&mut l, &q, 10);
        for i in 0..8 {
            l.complete(p(i), Ok(MerleImage::default()));
        }
        assert!(l.cache.contains(&p(10)), "current image evicted");
        for path in window(&l) {
            assert!(l.cache.contains(&path), "{} evicted", path.display());
        }
    }

    #[test]
    fn step_back_is_served_from_the_buffer() {
        let q = JobQueue::default();
        let mut l = loader(20, 0);
        l.show();
        navigate(&mut l, &q, 0);
        for _ in 0..8 {
            navigate(&mut l, &q, 1);
        }
        let before = decodes();
        assert_eq!(navigate(&mut l, &q, -1), 0);
        assert_eq!(navigate(&mut l, &q, -1), 0);
        assert_eq!(decodes(), before);
    }

    #[test]
    fn schedule_queues_neighbours_by_priority() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        l.schedule_prefetch(&q);
        assert_eq!(q.drain(), [p(1), p(2), p(4), p(3)]);
    }

    #[test]
    fn reschedule_drops_stale_and_skips_running_and_cached() {
        let q = JobQueue::default();
        let mut l = loader(5, 0);
        l.schedule_prefetch(&q); // queued: 1, 2, 4, 3
        let running = q.pop().expect("job"); // a worker takes 1
        assert_eq!(running, p(1));
        l.complete(p(4), Ok(MerleImage::default())); // 4 is now cached

        l.step(1);
        l.schedule_prefetch(&q);

        // neighbours of 1 are 2, 3, 0, 4: 1 is current and running, 4 cached
        assert_eq!(q.drain(), [p(2), p(3), p(0)]);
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
