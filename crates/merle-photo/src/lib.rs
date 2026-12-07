// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Open a single photo file (RAW via rawler, JPEG/PNG via image): embedded
//! preview, orientation, AF points and metadata. One file, synchronous, no
//! caching.
//!
//! Placeholder: no functionality yet.

pub use crate::error::PhotoError;
use image::{DynamicImage, GenericImageView, RgbaImage};
use std::borrow::Cow;
use std::num::NonZero;
use std::path::Path;
use std::sync::LazyLock;
use std::thread;
use tracing::{Span, debug_span, field, instrument};

mod error;

/// Building a `RawLoader` parses rawler's whole camera database, which costs
/// tens of milliseconds, so it is done once per process instead of per file.
static RAW_LOADER: LazyLock<rawler::RawLoader> = LazyLock::new(rawler::RawLoader::new);

#[derive(Debug, Clone, Default)]
pub struct MerleMetaData {
    pub orientation: Option<u16>,
    pub exposure_time: Option<f32>,
    pub fnumber: Option<f32>,
    pub aperture_value: Option<f32>,
    pub iso_speed_ratings: Option<u16>,
    pub iso_speed: Option<u32>,
    pub shutter_speed_value: Option<f32>,
    pub max_aperture_value: Option<f32>,
    pub focal_length: Option<f32>,
    pub lens_make: Option<String>,
    pub lens_model: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct MerleImage {
    pub preview_image: DynamicImage,
    pub metadata: Option<MerleMetaData>,
}

impl MerleImage {
    #[instrument(skip_all, fields(path = %path.display(), width = field::Empty, height = field::Empty))]
    pub fn open(path: &Path) -> Result<Self, PhotoError> {
        let loader = debug_span!("raw_loader").in_scope(|| &*RAW_LOADER);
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
            exposure_time: raw_metadata.exif.exposure_time.map(|f| f.as_f32()),
            fnumber: raw_metadata.exif.fnumber.map(|f| f.as_f32()),
            aperture_value: raw_metadata.exif.aperture_value.map(|f| f.as_f32()),
            iso_speed_ratings: raw_metadata.exif.iso_speed_ratings,
            iso_speed: raw_metadata.exif.iso_speed,
            shutter_speed_value: raw_metadata.exif.shutter_speed_value.map(|f| f.as_f32()),
            max_aperture_value: raw_metadata.exif.max_aperture_value.map(|f| f.as_f32()),
            focal_length: raw_metadata.exif.focal_length.map(|f| f.as_f32()),
            lens_make: raw_metadata.exif.lens_make,
            lens_model: raw_metadata.exif.lens_model,
        };
        Ok(Self { preview_image, metadata: Some(metadata) })
    }

    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        self.preview_image.dimensions()
    }

    /// Converts the preview to RGBA8 using up to `threads` threads. Pass one
    /// when other decodes already keep the cores busy.
    #[must_use]
    #[instrument(skip_all)]
    pub fn into_rgba8(mut self, threads: NonZero<usize>) -> Self {
        if !matches!(self.preview_image, DynamicImage::ImageRgba8(_)) {
            self.preview_image = to_rgba8(&self.preview_image, threads).into();
        }
        self
    }

    #[must_use]
    pub fn rgba8(&self, max_dim: u32) -> Cow<'_, RgbaImage> {
        let (width, height) = self.dimensions();
        let fits = width <= max_dim && height <= max_dim;
        let threads = all_cores();
        match &self.preview_image {
            DynamicImage::ImageRgba8(rgba) if fits => Cow::Borrowed(rgba),
            preview if fits => Cow::Owned(to_rgba8(preview, threads)),
            preview => Cow::Owned(to_rgba8(&preview.thumbnail(max_dim, max_dim), threads)),
        }
    }
}

/// Every core, for work nothing else is competing with.
fn all_cores() -> NonZero<usize> {
    thread::available_parallelism().unwrap_or(NonZero::<usize>::MIN)
}

fn to_rgba8(image: &DynamicImage, threads: NonZero<usize>) -> RgbaImage {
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
