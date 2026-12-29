use std::iter;
use std::sync::Arc;
use std::thread;

use crossbeam_channel::{Receiver, Sender, never, select, unbounded};
use tracing::{debug, warn};

use super::pool::{self, CloseOnDrop, Decoded, JobQueue};
use crate::{LoaderError, MerleImageLoader};

/// A request for the loader thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Next,
    Prev,
    StartPrefetch,
}

impl Command {
    fn offset(self) -> isize {
        match self {
            Self::Next => 1,
            Self::Prev => -1,
            Self::StartPrefetch => 0,
        }
    }
}

/// Runs a [`MerleLoader`] on its own thread, with a worker pool decoding
/// neighbours in parallel. Sending never blocks; images arrive through the
/// loader's callback.
///
/// Dropping the handle stops the loader thread after its current decode,
/// which closes the job queue so workers exit after theirs. Nothing is
/// joined, so quitting never waits on a RAW decode.
#[derive(Debug)]
pub struct LoaderHandle {
    tx: Sender<Command>,
}

impl LoaderHandle {
    pub fn spawn(loader: MerleImageLoader) -> Result<Self, LoaderError> {
        let (tx, cmds) = unbounded();
        let (done_tx, done) = unbounded();
        let queue = Arc::new(JobQueue::default());
        pool::spawn_workers(loader.workers(), &queue, loader.decoder(), &done_tx)?;
        // Only workers may hold senders, so `done` disconnects if they all die.
        drop(done_tx);

        // Closes the queue if the loader thread exits, panics, or never starts.
        let guard = CloseOnDrop(queue);
        thread::Builder::new()
            .name("merle-loader".into())
            .spawn(move || {
                let guard = guard;
                run(loader, &cmds, done, &guard.0);
            })
            .map_err(LoaderError::Spawn)?;
        Ok(Self { tx })
    }

    pub fn send(&self, cmd: Command) {
        if self.tx.send(cmd).is_err() {
            warn!(?cmd, "loader thread is gone");
        }
    }
}

fn run(
    mut loader: MerleImageLoader,
    cmds: &Receiver<Command>,
    mut done: Receiver<Decoded>,
    queue: &JobQueue,
) {
    loader.show();
    // See `Command::StartPrefetch`.
    let mut prefetch = false;
    loop {
        select! {
            recv(cmds) -> cmd => {
                let Ok(cmd) = cmd else { return };
                let batch: Vec<Command> = iter::once(cmd).chain(cmds.try_iter()).collect();
                let offset = batch.iter().copied().map(Command::offset).sum::<isize>();
                let released = !prefetch && batch.contains(&Command::StartPrefetch);
                prefetch |= released;
                if offset != 0 {
                    debug!(offset, "navigate");
                    loader.step(offset);
                    loader.retarget(queue);
                    loader.show();
                }
                if prefetch && (released || offset != 0) {
                    loader.schedule_prefetch(queue);
                }
            }
            recv(done) -> decoded => {
                if let Ok((path, result)) = decoded {
                    loader.complete(path, result);
                } else {
                    warn!("all prefetch workers are gone, continuing without prefetch");
                    loader.prefetch_lost();
                    done = never();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::mem::DropGuard;
    use std::num::NonZeroUsize;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::Duration;

    use merle_photo::MerleImage;

    use super::*;

    /// A folder of fake (undecodable) RAWs, removed on drop; the shown path
    /// is recovered from the `LoadImage` error the callback receives.
    type Fixture = DropGuard<PathBuf, fn(PathBuf)>;

    fn fixture(name: &str, count: usize) -> Fixture {
        let dir = std::env::temp_dir().join(format!("merle-loader-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create fixture dir");
        for i in 0..count {
            fs::write(dir.join(format!("{i}.cr2")), b"not a raw").expect("write fixture");
        }
        DropGuard::new(dir, |dir| {
            let _ = fs::remove_dir_all(dir);
        })
    }

    fn name_of(r: Result<Arc<MerleImage>, LoaderError>) -> String {
        let Err(LoaderError::LoadImage { path, .. }) = r else { panic!("expected error") };
        path.file_name().expect("file name").to_string_lossy().into_owned()
    }

    /// Runs the loop inline with no workers, so the shown order is deterministic.
    fn shown_names(dir: &Path, start: &str, cmds: &[Command]) -> Vec<String> {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&shown);
        let loader = MerleImageLoader::new_start_image(2, dir, start.as_ref(), move |r| {
            sink.lock().expect("poisoned").push(name_of(r));
        })
        .expect("loader");

        let (tx, rx) = unbounded();
        for &cmd in cmds {
            tx.send(cmd).expect("send");
        }
        drop(tx);
        run(loader, &rx, never(), &JobQueue::default());

        shown.lock().expect("poisoned").clone()
    }

    #[test]
    fn queued_commands_are_coalesced() {
        let dir = fixture("coalesce", 5);
        let names = shown_names(&dir, "0.cr2", &[Command::Next, Command::Next, Command::Prev]);
        assert_eq!(names, ["0.cr2", "1.cr2"]);
    }

    #[test]
    fn net_zero_shows_nothing_new() {
        let dir = fixture("zero", 5);
        let names = shown_names(&dir, "2.cr2", &[Command::Next, Command::Prev]);
        assert_eq!(names, ["2.cr2"]);
    }

    #[test]
    fn prev_wraps_to_last() {
        let dir = fixture("wrap", 5);
        let names = shown_names(&dir, "0.cr2", &[Command::Prev]);
        assert_eq!(names, ["0.cr2", "4.cr2"]);
    }

    /// Runs the loop inline and returns the prefetch jobs left queued.
    fn queued_after(dir: &Path, cmds: &[Command]) -> Vec<PathBuf> {
        let loader =
            MerleImageLoader::new_start_image(2, dir, "0.cr2".as_ref(), |_| {}).expect("loader");
        let (tx, rx) = unbounded();
        for &cmd in cmds {
            tx.send(cmd).expect("send");
        }
        drop(tx);
        let queue = JobQueue::default();
        run(loader, &rx, never(), &queue);
        queue.drain()
    }

    #[test]
    fn prefetch_waits_for_start_prefetch() {
        let dir = fixture("start-prefetch", 6);
        assert!(queued_after(&dir, &[]).is_empty(), "nothing before StartPrefetch");
        assert!(queued_after(&dir, &[Command::Next]).is_empty(), "navigating does not start it");
        assert!(!queued_after(&dir, &[Command::StartPrefetch]).is_empty(), "StartPrefetch queues");
        assert!(
            !queued_after(&dir, &[Command::StartPrefetch, Command::Next]).is_empty(),
            "navigating keeps prefetching once started"
        );
    }

    #[test]
    fn spawned_handle_shows_with_workers_running() {
        let dir = fixture("spawn", 6);
        let (shown_tx, shown_rx) = unbounded();
        let loader = MerleImageLoader::new_start_image(2, &dir, "0.cr2".as_ref(), move |r| {
            let _ = shown_tx.send(name_of(r));
        })
        .expect("loader")
        .with_workers(NonZeroUsize::new(3).expect("non-zero"));

        let handle = LoaderHandle::spawn(loader).expect("spawn");
        let timeout = Duration::from_secs(5);
        assert_eq!(shown_rx.recv_timeout(timeout).expect("first image"), "0.cr2");
        handle.send(Command::Next);
        assert_eq!(shown_rx.recv_timeout(timeout).expect("next image"), "1.cr2");
    }
}
