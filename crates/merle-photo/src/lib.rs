// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Open a single photo file (RAW via rawler, raster formats via image): embedded
//! preview, orientation, AF points and metadata. One file, synchronous, no
//! caching.

use image::RgbaImage;
use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use tracing::{Span, field, instrument};

mod error;
mod file;
mod kind;
mod metadata;
mod preview;

pub use crate::error::PhotoError;
pub use crate::file::PhotoFile;
pub use crate::kind::PhotoKind;
pub use crate::metadata::{MerleMetaData, MetaField, MetaValue, Rational, SRational};
pub use crate::preview::Preview;

pub fn warm_up() {
    file::raw_loader();
}

#[derive(Debug, Clone, Default)]
pub struct PhotoInfo {
    pub path: PathBuf,
    pub kind: PhotoKind,
    pub metadata: MerleMetaData,
}

#[derive(Debug, Clone, Default)]
pub struct MerleImage {
    pub info: PhotoInfo,
    pub preview: Preview,
}

impl MerleImage {
    #[instrument(skip_all, fields(path = %path.display(), width = field::Empty, height = field::Empty))]
    pub fn open(path: &Path) -> Result<Self, PhotoError> {
        let PhotoFile { info, source } = PhotoFile::open(path)?;
        let preview = source.preview(path)?;
        let (width, height) = preview.dimensions();
        Span::current().record("width", width).record("height", height);
        Ok(Self { info, preview })
    }

    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        self.preview.dimensions()
    }

    #[must_use]
    pub fn into_rgba8(self, threads: NonZeroUsize) -> Self {
        Self { preview: self.preview.into_rgba8(threads), ..self }
    }

    #[must_use]
    pub fn rgba8(&self, max_dim: u32, threads: NonZeroUsize) -> Cow<'_, RgbaImage> {
        self.preview.rgba8(max_dim, threads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::jpeg::JpegEncoder;
    use image::{ImageEncoder, RgbImage};
    use std::fs;

    /// A minimal big-endian TIFF/EXIF block holding only `Orientation`.
    fn exif_orientation(value: u8) -> Vec<u8> {
        let mut exif = b"MM\x00\x2a\x00\x00\x00\x08".to_vec();
        exif.extend_from_slice(&[0, 1]); // one entry
        exif.extend_from_slice(&[0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, value, 0, 0]);
        exif.extend_from_slice(&[0, 0, 0, 0]); // no next IFD
        exif
    }

    fn write_jpeg(name: &str, exif: Option<Vec<u8>>) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("merle-photo-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join(name);
        let pixels = RgbImage::from_pixel(6, 4, image::Rgb([200, 100, 50]));
        let mut encoder = JpegEncoder::new(fs::File::create(&path).expect("create jpeg"));
        if let Some(exif) = exif {
            encoder.set_exif_metadata(exif).expect("jpeg takes exif");
        }
        encoder.write_image(&pixels, 6, 4, image::ExtendedColorType::Rgb8).expect("encode jpeg");
        path
    }

    #[test]
    fn opens_jpeg_without_exif() {
        let path = write_jpeg("plain.jpg", None);
        let image = MerleImage::open(&path).expect("open jpeg");
        assert_eq!(image.info.kind, PhotoKind::Raster);
        assert_eq!(image.dimensions(), (6, 4));
        assert_eq!(image.info.metadata.orientation, None);
    }

    #[test]
    fn jpeg_orientation_comes_from_exif() {
        let path = write_jpeg("portrait.JPEG", Some(exif_orientation(6)));
        let image = MerleImage::open(&path).expect("open jpeg");
        assert_eq!(image.info.metadata.orientation, Some(6));
    }

    #[test]
    fn unsupported_extension_is_rejected_before_reading() {
        let err =
            MerleImage::open(Path::new("/does/not/exist.avif")).expect_err("avif must be rejected");
        assert!(matches!(err, PhotoError::Unsupported { .. }), "{err:?}");
    }
}
