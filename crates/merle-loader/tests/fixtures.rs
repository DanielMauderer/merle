// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loader over the committed JPEG fixtures in `testdata/fixtures/jpeg/`:
//! real files, real decodes, the real worker pool. Runs on every platform.

use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use merle_loader::{Command, LoaderHandle, MerleImageLoader};

/// `(file name, width, height)` of a shown image.
type Shown = (String, u32, u32);

const EXIF: (&str, u32, u32) = ("canon-eos-1200d-exif.jpg", 1280, 853);
const NO_EXIF: (&str, u32, u32) = ("clun-lake-no-exif.jpg", 1000, 718);

#[test]
fn walks_the_fixture_folder_and_wraps_around() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fixtures/jpeg");
    let (tx, rx) = mpsc::channel();
    let loader = MerleImageLoader::new_start_image(1, &dir, EXIF.0.as_ref(), move |result| {
        let shown = result.map(|image| {
            let name =
                image.info.path.file_name().expect("file name").to_string_lossy().into_owned();
            let (width, height) = image.preview.dimensions();
            (name, width, height)
        });
        let _ = tx.send(shown.map_err(|err| format!("{err}: {err:?}")));
    })
    .expect("loader")
    .with_workers(NonZeroUsize::new(2).expect("non-zero"));
    let handle = LoaderHandle::spawn(loader).expect("spawn");

    let next_shown = || -> Shown {
        rx.recv_timeout(Duration::from_secs(30)).expect("an image is shown").expect("decodes")
    };
    let expect = |(name, width, height): (&str, u32, u32)| (name.to_owned(), width, height);

    assert_eq!(next_shown(), expect(EXIF));
    handle.send(Command::Next);
    assert_eq!(next_shown(), expect(NO_EXIF));
    handle.send(Command::Next);
    assert_eq!(next_shown(), expect(EXIF), "next wraps to the first file");
    handle.send(Command::Prev);
    assert_eq!(next_shown(), expect(NO_EXIF), "prev wraps to the last file");
}
