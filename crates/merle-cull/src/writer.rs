// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use tracing::warn;

use crate::{Rating, RatingChange};

pub trait Rateable: Send + Sync + 'static {
    type Error: fmt::Display;

    fn rating(&self) -> Rating;

    fn set_rating(&self, rating: Rating) -> Result<(), Self::Error>;
}

type Job<T> = (Arc<T>, RatingChange);

pub struct RatingWriter<T: Rateable> {
    jobs: Option<Sender<Job<T>>>,
    thread: Option<JoinHandle<()>>,
}

impl<T: Rateable> fmt::Debug for RatingWriter<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RatingWriter").finish_non_exhaustive()
    }
}

impl<T: Rateable> RatingWriter<T> {
    pub fn spawn(on_saved: impl Fn(Arc<T>) + Send + 'static) -> io::Result<Self> {
        let (jobs, rx) = mpsc::channel::<Job<T>>();
        let thread =
            thread::Builder::new().name("merle-rating-writer".into()).spawn(move || {
                for (item, change) in rx {
                    if save(item.as_ref(), change) {
                        on_saved(item);
                    }
                }
            })?;
        Ok(Self { jobs: Some(jobs), thread: Some(thread) })
    }

    pub fn send(&self, item: Arc<T>, change: RatingChange) {
        if let Some(jobs) = &self.jobs
            && jobs.send((item, change)).is_err()
        {
            warn!("rating writer thread is gone, rating not saved");
        }
    }
}

impl<T: Rateable> Drop for RatingWriter<T> {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            warn!("rating writer thread panicked");
        }
    }
}

fn save<T: Rateable>(item: &T, change: RatingChange) -> bool {
    let current = item.rating();
    let rating = change.apply(current);
    if rating == current {
        return false;
    }
    if let Err(err) = item.set_rating(rating) {
        warn!(error = %err, ?rating, "cannot save rating");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    #[derive(Debug, Default)]
    struct Fake {
        rating: Mutex<Rating>,
        fail: bool,
    }

    impl Rateable for Fake {
        type Error = &'static str;

        fn rating(&self) -> Rating {
            *self.rating.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        }

        fn set_rating(&self, rating: Rating) -> Result<(), Self::Error> {
            if self.fail {
                return Err("disk full");
            }
            *self.rating.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = rating;
            Ok(())
        }
    }

    fn writer() -> (RatingWriter<Fake>, Receiver<Arc<Fake>>) {
        let (tx, rx) = mpsc::channel();
        let writer = RatingWriter::spawn(move |item| {
            let _ = tx.send(item);
        });
        (writer.expect("spawn writer"), rx)
    }

    #[test]
    fn steps_add_up_in_order() {
        let (writer, saved) = writer();
        let item = Arc::new(Fake::default());
        writer.send(Arc::clone(&item), RatingChange::Up);
        writer.send(Arc::clone(&item), RatingChange::Up);
        drop(writer);
        assert_eq!(item.rating(), Rating::Two);
        assert_eq!(saved.try_iter().count(), 2);
    }

    #[test]
    fn unchanged_rating_is_not_saved() {
        let (writer, saved) = writer();
        let item = Arc::new(Fake::default());
        writer.send(Arc::clone(&item), RatingChange::Set(Rating::Unrated));
        drop(writer);
        assert!(saved.recv_timeout(Duration::from_millis(50)).is_err());
    }

    #[test]
    fn failed_save_still_reports() {
        let (writer, saved) = writer();
        let item = Arc::new(Fake { fail: true, ..Fake::default() });
        writer.send(Arc::clone(&item), RatingChange::Set(Rating::Three));
        drop(writer);
        assert_eq!(item.rating(), Rating::Unrated);
        assert_eq!(saved.try_iter().count(), 1);
    }
}
