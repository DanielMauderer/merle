// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Open a single photo file (RAW via rawler, JPEG/PNG via image): embedded
//! preview, orientation, AF points and metadata. One file, synchronous, no
//! caching.
//!
//! Placeholder: no functionality yet.

pub use crate::error::PhotoError;
pub use crate::sidecar::MerleSidecar;
use image::{DynamicImage, GenericImageView, RgbaImage};
use merle_cull::{Rateable, Rating};
use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use tracing::{Span, debug_span, field, instrument};

mod error;
mod metadata;
mod sidecar;

pub use crate::metadata::{MerleMetaData, MetaField, MetaValue, Rational, SRational};

/// Building a `RawLoader` parses rawler's whole camera database, which costs
/// tens of milliseconds, so it is done once per process instead of per file.
static RAW_LOADER: OnceLock<rawler::RawLoader> = OnceLock::new();

fn raw_loader() -> &'static rawler::RawLoader {
    RAW_LOADER.get_or_init(|| debug_span!("raw_loader_init").in_scope(rawler::RawLoader::new))
}

pub fn warm_up() {
    raw_loader();
}

#[derive(Debug, Default)]
pub struct MerleImage {
    pub path: PathBuf,
    pub preview_image: DynamicImage,
    pub metadata: Option<MerleMetaData>,
    pub sidecar: Mutex<MerleSidecar>,
}

impl MerleImage {
    #[instrument(skip_all, fields(path = %path.display(), width = field::Empty, height = field::Empty))]
    pub fn open(path: &Path) -> Result<Self, PhotoError> {
        let loader = raw_loader();
        let source = debug_span!("raw_source")
            .in_scope(|| rawler::rawsource::RawSource::new_lazy(path))
            .map_err(|source| PhotoError::Read { path: path.to_owned(), source })?;

        let decoder = debug_span!("get_decoder").in_scope(|| loader.get_decoder(&source)).map_err(
            |source| PhotoError::Decode { path: path.to_owned(), source: Box::new(source) },
        )?;
        let preview_image = debug_span!("preview_image")
            .in_scope(|| {
                decoder.preview_image(&source, &rawler::decoders::RawDecodeParams::default())
            })
            .map_err(|source| PhotoError::Preview {
                path: path.to_owned(),
                source: Box::new(source),
            })?
            .ok_or_else(|| PhotoError::NoPreview { path: path.to_owned() })?;
        let raw_metadata =
            decoder.raw_metadata(&source, &rawler::decoders::RawDecodeParams::default()).map_err(
                |source| PhotoError::Metadata { path: path.to_owned(), source: Box::new(source) },
            )?;
        let (width, height) = preview_image.dimensions();
        Span::current().record("width", width).record("height", height);

        let metadata = MerleMetaData {
            orientation: raw_metadata.exif.orientation,
            exposure_time: raw_metadata.exif.exposure_time.map(Rational::from),
            fnumber: raw_metadata.exif.fnumber.map(|f| f.as_f32()),
            aperture_value: raw_metadata.exif.aperture_value.map(|f| f.as_f32()),
            iso_speed_ratings: raw_metadata.exif.iso_speed_ratings,
            iso_speed: raw_metadata.exif.iso_speed,
            exposure_bias: raw_metadata.exif.exposure_bias.map(SRational::from),
            max_aperture_value: raw_metadata.exif.max_aperture_value.map(|f| f.as_f32()),
            focal_length: raw_metadata.exif.focal_length.map(|f| f.as_f32()),
            lens_make: raw_metadata.exif.lens_make,
            lens_model: raw_metadata.exif.lens_model,
        };
        Ok(Self {
            path: path.to_owned(),
            preview_image,
            metadata: Some(metadata),
            sidecar: Mutex::new(MerleSidecar::new(path)),
        })
    }

    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        self.preview_image.dimensions()
    }

    /// Converts the preview to RGBA8 using up to `threads` threads. Pass one
    /// when other decodes already keep the cores busy.
    #[must_use]
    #[instrument(skip_all)]
    pub fn into_rgba8(mut self, threads: NonZeroUsize) -> Self {
        if !matches!(self.preview_image, DynamicImage::ImageRgba8(_)) {
            self.preview_image = to_rgba8(&self.preview_image, threads).into();
        }
        self
    }

    #[must_use]
    pub fn rgba8(&self, max_dim: u32, threads: NonZeroUsize) -> Cow<'_, RgbaImage> {
        let (width, height) = self.dimensions();
        let fits = width <= max_dim && height <= max_dim;
        match &self.preview_image {
            DynamicImage::ImageRgba8(rgba) if fits => Cow::Borrowed(rgba),
            preview if fits => Cow::Owned(to_rgba8(preview, threads)),
            preview => Cow::Owned(to_rgba8(&preview.thumbnail(max_dim, max_dim), threads)),
        }
    }
}

impl Rateable for MerleImage {
    type Error = PhotoError;

    fn rating(&self) -> Rating {
        self.sidecar.lock().unwrap_or_else(PoisonError::into_inner).rating()
    }

    fn set_rating(&self, rating: Rating) -> Result<(), PhotoError> {
        self.sidecar.lock().unwrap_or_else(PoisonError::into_inner).set_rating(rating)
    }
}

fn to_rgba8(image: &DynamicImage, threads: NonZeroUsize) -> RgbaImage {
    let DynamicImage::ImageRgb8(rgb) = image else { return image.to_rgba8() };
    let (width, height) = rgb.dimensions();
    let src = rgb.as_raw();
    let mut rgba = RgbaImage::new(width, height);

    let threads = threads.get();
    let band_px = (src.len() / 3).div_ceil(threads).max(1);
    thread::scope(|scope| {
        for (dst, src) in rgba.chunks_mut(band_px * 4).zip(src.chunks(band_px * 3)) {
            scope.spawn(move || {
                for (out, px) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<3>().0) {
                    *out = [px[0], px[1], px[2], u8::MAX];
                }
            });
        }
    });

    rgba
}
