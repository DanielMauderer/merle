use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use crossbeam_channel::Sender;
use merle_photo::MerleImage;

use crate::LoaderError;

/// Turns a file into a cached image, using up to the given number of threads.
/// A plain `fn` so tests can swap it out.
pub(crate) type Decoder = fn(&Path, NonZeroUsize) -> Result<MerleImage, LoaderError>;

/// A finished prefetch, sent back to the loader thread.
pub(crate) type Decoded = (PathBuf, Result<MerleImage, LoaderError>);

/// Runs `decode`, turning a panic into [`LoaderError::DecodePanic`] so one
/// malformed file cannot take down a worker or the loader thread.
pub(crate) fn decode_guarded(
    decode: Decoder,
    path: &Path,
    threads: NonZeroUsize,
) -> Result<MerleImage, LoaderError> {
    panic::catch_unwind(|| decode(path, threads))
        .unwrap_or_else(|_| Err(LoaderError::DecodePanic { path: path.to_owned() }))
}

/// Prefetch jobs the loader thread can reorder or discard while workers wait
/// on them. Unlike a channel, pending jobs can be pulled back out.
#[derive(Debug, Default)]
pub(crate) struct JobQueue {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Debug, Default)]
struct State {
    jobs: VecDeque<PathBuf>,
    closed: bool,
}

impl JobQueue {
    fn lock(&self) -> MutexGuard<'_, State> {
        // The state stays consistent even if a holder panicked.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Removes and returns every job no worker has started yet.
    pub(crate) fn drain(&self) -> Vec<PathBuf> {
        self.lock().jobs.drain(..).collect()
    }

    /// Appends jobs in priority order (front is taken first).
    pub(crate) fn extend(&self, jobs: impl IntoIterator<Item = PathBuf>) {
        self.lock().jobs.extend(jobs);
        self.ready.notify_all();
    }

    /// Blocks until a job is available. `None` once the queue is closed.
    pub(crate) fn pop(&self) -> Option<PathBuf> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(job) = state.jobs.pop_front() {
                return Some(job);
            }
            state = self.ready.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Wakes every worker and makes them exit after their current decode.
    pub(crate) fn close(&self) {
        self.lock().closed = true;
        self.ready.notify_all();
    }
}

/// Closes the queue when dropped, so workers also stop if the loader thread
/// panics.
#[derive(Debug)]
pub(crate) struct CloseOnDrop(pub(crate) Arc<JobQueue>);

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// Starts `count` detached workers that decode jobs from `queue` and report
/// back on `done`. On error, the workers already started are stopped.
pub(crate) fn spawn_workers(
    count: NonZeroUsize,
    queue: &Arc<JobQueue>,
    decode: Decoder,
    done: &Sender<Decoded>,
) -> Result<(), LoaderError> {
    for i in 0..count.get() {
        let jobs = Arc::clone(queue);
        let done = done.clone();
        let spawned = thread::Builder::new().name(format!("merle-decode-{i}")).spawn(move || {
            while let Some(path) = jobs.pop() {
                let result = decode_guarded(decode, &path, NonZeroUsize::MIN);
                if done.send((path, result)).is_err() {
                    break;
                }
            }
        });
        if let Err(err) = spawned {
            queue.close();
            return Err(LoaderError::Spawn(err));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_returns_only_unstarted_jobs() {
        let q = JobQueue::default();
        q.extend(["a", "b", "c"].map(PathBuf::from));
        assert_eq!(q.pop(), Some(PathBuf::from("a")));
        assert_eq!(q.drain(), ["b", "c"].map(PathBuf::from));
    }

    #[test]
    fn decode_panic_becomes_error() {
        fn panicking(_: &Path, _: NonZeroUsize) -> Result<MerleImage, LoaderError> {
            panic!("malformed raw");
        }
        let r = decode_guarded(panicking, Path::new("bad.cr2"), NonZeroUsize::MIN);
        assert!(
            matches!(r, Err(LoaderError::DecodePanic { path }) if path == Path::new("bad.cr2"))
        );
    }

    #[test]
    fn close_wakes_blocked_worker() {
        let q = Arc::new(JobQueue::default());
        let worker = thread::spawn({
            let q = Arc::clone(&q);
            move || q.pop()
        });
        q.close();
        assert_eq!(worker.join().expect("worker panicked"), None);
    }
}
