use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use tracing::{debug, warn};

use crate::{LoaderError, MerleLoader};

/// A navigation request for the loader thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Next,
    Prev,
}

impl Command {
    fn offset(self) -> isize {
        match self {
            Self::Next => 1,
            Self::Prev => -1,
        }
    }
}

/// Runs a [`MerleLoader`] on its own thread. Sending never blocks; images
/// arrive through the loader's callback.
///
/// Dropping the handle stops the thread after its current decode. It is not
/// joined, so quitting never waits on a RAW decode.
#[derive(Debug)]
pub struct LoaderHandle {
    tx: Sender<Command>,
}

impl LoaderHandle {
    /// Moves `loader` onto a new thread, shows its current image and starts
    /// prefetching.
    pub fn spawn(loader: MerleLoader) -> Result<Self, LoaderError> {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("merle-loader".into())
            .spawn(move || run(loader, &rx))
            .map_err(LoaderError::Spawn)?;
        Ok(Self { tx })
    }

    pub fn send(&self, cmd: Command) {
        if self.tx.send(cmd).is_err() {
            warn!(?cmd, "loader thread is gone");
        }
    }
}

enum Prefetch {
    Done,
    Interrupted(Command),
    Disconnected,
}

fn run(mut loader: MerleLoader, rx: &Receiver<Command>) {
    loader.show();
    loop {
        let first = match prefetch(&mut loader, rx) {
            Prefetch::Interrupted(cmd) => cmd,
            Prefetch::Done => match rx.recv() {
                Ok(cmd) => cmd,
                Err(_) => return,
            },
            Prefetch::Disconnected => return,
        };

        // Coalesce everything queued up into one jump.
        let mut offset = first.offset();
        // On disconnect still show the target; the next recv ends the loop.
        while let Ok(cmd) = rx.try_recv() {
            offset += cmd.offset();
        }
        debug!(offset, "navigate");
        if offset != 0 {
            loader.step(offset);
            loader.show();
        }
    }
}

/// Warms neighbours nearest first, bailing out as soon as a new command
/// arrives so the next shown image never waits on a prefetch.
fn prefetch(loader: &mut MerleLoader, rx: &Receiver<Command>) -> Prefetch {
    for offset in loader.warm_order() {
        match rx.try_recv() {
            Ok(cmd) => return Prefetch::Interrupted(cmd),
            Err(TryRecvError::Disconnected) => return Prefetch::Disconnected,
            Err(TryRecvError::Empty) => loader.warm(offset),
        }
    }
    Prefetch::Done
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A folder of fake (undecodable) RAWs; the shown path is recovered from
    /// the `LoadImage` error the callback receives.
    fn fixture(name: &str, count: usize) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("merle-loader-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create fixture dir");
        for i in 0..count {
            fs::write(dir.join(format!("{i}.cr2")), b"not a raw").expect("write fixture");
        }
        dir
    }

    fn shown_names(dir: &Path, start: &str, cmds: &[Command]) -> Vec<String> {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&shown);
        let loader = MerleLoader::new_start_image(2, dir, start.as_ref(), move |r| {
            let Err(LoaderError::LoadImage { path, .. }) = r else { panic!("expected error") };
            let name = path.file_name().expect("file name").to_string_lossy().into_owned();
            sink.lock().expect("poisoned").push(name);
        })
        .expect("loader");

        let (tx, rx) = mpsc::channel();
        for &cmd in cmds {
            tx.send(cmd).expect("send");
        }
        drop(tx);
        run(loader, &rx);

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
}
