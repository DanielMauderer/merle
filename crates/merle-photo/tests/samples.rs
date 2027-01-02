// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Snapshot tests over real files, one trial per file.
//!
//! - `jpeg::*`: the committed fixtures in `testdata/fixtures/jpeg/`. Run on
//!   Linux only, where the pixel hashes were recorded.
//! - `raw::*`: the samples in `testdata/raw-samples.txt`. Ignored unless
//!   `MERLE_SAMPLES_DIR` names the folder `scripts/fetch-samples.sh` filled
//!   (relative paths are taken from the workspace root). Only the `quick` set
//!   runs, unless `MERLE_SAMPLES_SET=full`. A selected sample that is missing
//!   fails instead of being skipped.
//!
//! A snapshot is the whole [`MerleImage`], with the preview reduced to its
//! size, colour type and a BLAKE3 hash of its pixels, so it changes whenever
//! `MerleImage` or rawler's or image's output does. Errors rawler reports are
//! snapshotted too; any other error fails the trial.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use libtest_mimic::{Arguments, Failed, Trial};
use merle_photo::{MerleImage, PhotoError, PhotoInfo, Preview};

const MANIFEST: &str = include_str!("../../../testdata/raw-samples.txt");

fn main() -> ExitCode {
    let args = Arguments::from_args();
    let mut trials = jpeg_trials();
    trials.extend(raw_trials());
    libtest_mimic::run(&args, trials).exit_code()
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn jpeg_trials() -> Vec<Trial> {
    let dir = workspace_root().join("testdata/fixtures/jpeg");
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("read testdata/fixtures/jpeg")
        .map(|entry| entry.expect("read fixture entry").path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let name = file_name(&path);
            Trial::test(format!("jpeg::{name}"), move || check(&path, &name))
                .with_ignored_flag(!cfg!(target_os = "linux"))
        })
        .collect()
}

fn raw_trials() -> Vec<Trial> {
    let dir = env::var_os("MERLE_SAMPLES_DIR").map(|dir| workspace_root().join(dir));
    let full = match env::var("MERLE_SAMPLES_SET").as_deref() {
        Err(_) | Ok("quick") => false,
        Ok("full") => true,
        Ok(other) => panic!("MERLE_SAMPLES_SET must be `quick` or `full`, not `{other}`"),
    };
    manifest()
        .map(|(name, set)| {
            let selected = dir.is_some() && (full || set == "quick");
            let path = dir.as_deref().map(|dir| dir.join(name));
            Trial::test(format!("raw::{name}"), move || {
                let path = path.expect("only runs with MERLE_SAMPLES_DIR set");
                if !path.is_file() {
                    let flag = if full { " --full" } else { "" };
                    return Err(format!(
                        "{} is missing; run scripts/fetch-samples.sh{flag}",
                        path.display()
                    )
                    .into());
                }
                check(&path, name)
            })
            .with_ignored_flag(!selected)
        })
        .collect()
}

/// `(local name, set)` of every sample in the manifest.
fn manifest() -> impl Iterator<Item = (&'static str, &'static str)> {
    MANIFEST.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).map(|line| {
        let mut fields = line.split('|');
        let name = fields.next().expect("manifest line has a name");
        let set = fields.next().expect("manifest line has a set");
        (name, set)
    })
}

fn check(path: &Path, name: &str) -> Result<(), Failed> {
    let snapshot = match MerleImage::open(path) {
        Ok(image) => describe(image),
        Err(err) => rawler_error(name, &err).ok_or_else(|| format!("{err}: {err:?}"))?,
    };
    insta::assert_snapshot!(name, snapshot);
    Ok(())
}

/// Destructured without `..`, so a new field fails to compile until it is
/// added to the snapshot.
fn describe(image: MerleImage) -> String {
    let MerleImage {
        info: PhotoInfo { path, kind, metadata },
        preview: Preview { image: preview_image },
    } = image;
    format!(
        "file: {file}\n\
         kind: {kind:?}\n\
         preview: {width}x{height} {color:?}\n\
         preview_blake3: {hash}\n\
         metadata: {metadata:#?}\n",
        file = file_name(&path),
        width = preview_image.width(),
        height = preview_image.height(),
        color = preview_image.color(),
        hash = blake3::hash(preview_image.as_bytes()).to_hex(),
    )
}

/// The snapshot for an error rawler reported, or `None` for any other error.
fn rawler_error(name: &str, err: &PhotoError) -> Option<String> {
    let (stage, source) = match err {
        PhotoError::Decode { source, .. } => ("Decode", source),
        PhotoError::Preview { source, .. } => ("Preview", source),
        PhotoError::Metadata { source, .. } => ("Metadata", source),
        PhotoError::Read { .. }
        | PhotoError::NoPreview { .. }
        | PhotoError::Image { .. }
        | PhotoError::Unsupported { .. } => return None,
    };
    Some(format!("file: {name}\nerror: {stage}\nrawler: {source}\n"))
}

fn file_name(path: &Path) -> String {
    path.file_name().expect("path has a file name").to_string_lossy().into_owned()
}
