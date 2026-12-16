// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use tracing::warn;

use crate::sidecar::MerleSidecar;
use crate::{CullError, RatingChange, SidecarData};

/// What the store's thread did to one photo's sidecar.
#[derive(Debug)]
pub struct SidecarUpdate {
    /// The photo, not its sidecar.
    pub path: PathBuf,
    /// The data now on file. After a conflict this is the version from disk,
    /// not the one that was asked for.
    pub data: SidecarData,
    /// `Err` when the sidecar could not be read or the change was not saved.
    pub outcome: Result<(), CullError>,
}

enum Job {
    Load(PathBuf),
    Change(PathBuf, RatingChange),
}

type Snapshot = Arc<Mutex<HashMap<PathBuf, SidecarData>>>;

/// Sidecar data of a session, keyed by photo path.
///
/// One background thread owns every sidecar and does all file I/O, so there
/// is exactly one sidecar per path and the UI never waits on the disk. The UI
/// reads a snapshot with [`SidecarStore::data`]; it holds that lock only for
/// a map lookup. The data stays in memory for the whole session, whether or
/// not the photo is still decoded.
pub struct SidecarStore {
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    snapshot: Snapshot,
}

impl fmt::Debug for SidecarStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SidecarStore").finish_non_exhaustive()
    }
}

impl SidecarStore {
    /// `on_update` runs on the store's thread after each load or change that
    /// produced a result. A no-op change (already at that value) reports
    /// nothing.
    pub fn spawn(on_update: impl Fn(SidecarUpdate) + Send + 'static) -> io::Result<Self> {
        let (jobs, rx) = mpsc::channel::<Job>();
        let snapshot = Snapshot::default();
        let mut worker = Worker { sidecars: HashMap::new(), snapshot: Arc::clone(&snapshot) };
        let thread =
            thread::Builder::new().name("merle-sidecar-store".into()).spawn(move || {
                for job in rx {
                    if let Some(update) = worker.run(job) {
                        on_update(update);
                    }
                }
            })?;
        Ok(Self { jobs: Some(jobs), thread: Some(thread), snapshot })
    }

    /// Reads the sidecar of `photo` in the background. Each sidecar is read
    /// once per session; later calls for the same photo do nothing.
    pub fn load(&self, photo: &Path) {
        self.send(Job::Load(photo.to_owned()));
    }

    /// Applies `change` in the background, reading the sidecar first if
    /// needed.
    pub fn change(&self, photo: &Path, change: RatingChange) {
        self.send(Job::Change(photo.to_owned(), change));
    }

    /// The sidecar data of `photo`, or `None` while it is not read yet.
    #[must_use]
    pub fn data(&self, photo: &Path) -> Option<SidecarData> {
        self.snapshot.lock().unwrap_or_else(PoisonError::into_inner).get(photo).cloned()
    }

    fn send(&self, job: Job) {
        if let Some(jobs) = &self.jobs
            && jobs.send(job).is_err()
        {
            warn!("sidecar store thread is gone, change not saved");
        }
    }
}

impl Drop for SidecarStore {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            warn!("sidecar store thread panicked");
        }
    }
}

struct Worker {
    sidecars: HashMap<PathBuf, MerleSidecar>,
    snapshot: Snapshot,
}

impl Worker {
    fn run(&mut self, job: Job) -> Option<SidecarUpdate> {
        let (path, change) = match job {
            Job::Load(path) => (path, None),
            Job::Change(path, change) => (path, Some(change)),
        };

        let (sidecar, loaded) = match self.sidecars.entry(path.clone()) {
            Entry::Occupied(entry) => (entry.into_mut(), None),
            Entry::Vacant(entry) => {
                let (sidecar, outcome) = match MerleSidecar::load(&path) {
                    Ok(sidecar) => (sidecar, Ok(())),
                    Err(err) => (MerleSidecar::read_only(&path), Err(err)),
                };
                (entry.insert(sidecar), Some(outcome))
            }
        };

        let outcome = match (change, loaded) {
            (None, None) => return None,
            (_, Some(Err(err))) => Err(err),
            (None, Some(Ok(()))) => Ok(()),
            (Some(change), loaded) => {
                let current = sidecar.data().rating;
                let rating = change.apply(current);
                match (rating == current, loaded) {
                    (true, None) => return None,
                    (true, Some(_)) => Ok(()),
                    (false, _) => sidecar.set_rating(rating),
                }
            }
        };

        let data = sidecar.data().clone();
        self.snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.clone(), data.clone());
        Some(SidecarUpdate { path, data, outcome })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rating;
    use std::fs;
    use std::sync::mpsc::Receiver;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("merle-cull-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }

        fn photo(&self) -> PathBuf {
            self.0.join("a.NEF")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn store() -> (SidecarStore, Receiver<SidecarUpdate>) {
        let (tx, rx) = mpsc::channel();
        let store = SidecarStore::spawn(move |update| {
            let _ = tx.send(update);
        });
        (store.expect("spawn store"), rx)
    }

    fn on_disk(photo: &Path) -> Rating {
        MerleSidecar::load(photo).expect("read sidecar").data().rating
    }

    #[test]
    fn steps_add_up_in_order_and_persist() {
        let dir = TempDir::new("steps");
        let (store, updates) = store();
        store.change(&dir.photo(), RatingChange::Up);
        store.change(&dir.photo(), RatingChange::Up);
        drop(store);
        let updates: Vec<_> = updates.try_iter().collect();
        assert_eq!(updates.len(), 2);
        assert!(updates.iter().all(|u| u.outcome.is_ok()));
        assert_eq!(updates[1].data.rating, Rating::Two);
        assert_eq!(on_disk(&dir.photo()), Rating::Two);
    }

    #[test]
    fn load_reports_once_and_fills_snapshot() {
        let dir = TempDir::new("load");
        let (store, updates) = store();
        store.load(&dir.photo());
        store.load(&dir.photo());
        let first = updates.recv().expect("load update");
        assert_eq!(first.data.rating, Rating::Unrated);
        assert!(first.outcome.is_ok());
        assert_eq!(store.data(&dir.photo()).map(|d| d.rating), Some(Rating::Unrated));
        drop(store);
        assert_eq!(updates.try_iter().count(), 0);
    }

    #[test]
    fn unchanged_rating_is_not_reported() {
        let dir = TempDir::new("unchanged");
        let (store, updates) = store();
        store.load(&dir.photo());
        store.change(&dir.photo(), RatingChange::Set(Rating::Unrated));
        drop(store);
        assert_eq!(updates.try_iter().count(), 1);
    }

    #[test]
    fn unreadable_sidecar_reports_errors() {
        let dir = TempDir::new("unreadable");
        // A directory where the sidecar should be cannot be read as a file.
        fs::create_dir(dir.photo().with_added_extension("xmp")).expect("create blocker");
        let (store, updates) = store();
        store.change(&dir.photo(), RatingChange::Set(Rating::Three));
        store.change(&dir.photo(), RatingChange::Set(Rating::Three));
        drop(store);
        let updates: Vec<_> = updates.try_iter().collect();
        assert!(matches!(updates[0].outcome, Err(CullError::Read { .. })));
        assert!(matches!(updates[1].outcome, Err(CullError::SidecarReadOnly { .. })));
        assert!(updates.iter().all(|u| u.data.rating == Rating::Unrated));
    }

    #[test]
    fn conflict_keeps_disk_value() {
        let dir = TempDir::new("conflict");
        let (store, updates) = store();
        store.change(&dir.photo(), RatingChange::Set(Rating::Two));
        assert!(updates.recv().expect("first save").outcome.is_ok());

        // Another tool rewrites the sidecar behind the store's back.
        let mut other = MerleSidecar::load(&dir.photo()).expect("read sidecar");
        other.set_rating(Rating::Four).expect("external write");

        store.change(&dir.photo(), RatingChange::Set(Rating::One));
        let update = updates.recv().expect("conflict update");
        assert!(matches!(update.outcome, Err(CullError::SidecarConflict { .. })));
        assert_eq!(update.data.rating, Rating::Four);
        assert_eq!(store.data(&dir.photo()).map(|d| d.rating), Some(Rating::Four));
        drop(store);
        assert_eq!(on_disk(&dir.photo()), Rating::Four);
    }
}
