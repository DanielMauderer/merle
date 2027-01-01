// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use image::{DynamicImage, ImageDecoder, ImageReader};
use std::fmt;
use std::path::Path;
use std::sync::OnceLock;
use tracing::{debug_span, instrument};

use crate::{
    MerleImage, MerleMetaData, PhotoError, PhotoInfo, PhotoKind, Preview, Rational, SRational,
};

static RAW_LOADER: OnceLock<rawler::RawLoader> = OnceLock::new();

fn raw_loader() -> &'static rawler::RawLoader {
    RAW_LOADER.get_or_init(|| debug_span!("raw_loader_init").in_scope(rawler::RawLoader::new))
}

pub fn warm_up() {
    raw_loader();
}

pub struct PhotoFile {
    info: PhotoInfo,
    source: Source,
}

enum Source {
    Raw { source: rawler::rawsource::RawSource, decoder: Box<dyn rawler::decoders::Decoder> },
    Raster(Box<dyn ImageDecoder>),
}

impl fmt::Debug for PhotoFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PhotoFile").field("info", &self.info).finish_non_exhaustive()
    }
}

impl PhotoFile {
    #[instrument(skip_all, fields(path = %path.display()))]
    pub fn open(path: &Path) -> Result<Self, PhotoError> {
        match PhotoKind::from_path(path) {
            Some(PhotoKind::Raw) => Self::open_raw(path),
            Some(PhotoKind::Raster) => Self::open_raster(path),
            None => Err(PhotoError::Unsupported { path: path.to_owned() }),
        }
    }

    #[must_use]
    pub fn info(&self) -> &PhotoInfo {
        &self.info
    }

    pub fn into_image(self) -> Result<MerleImage, PhotoError> {
        let preview = self.source.preview(&self.info.path)?;
        Ok(MerleImage { info: self.info, preview })
    }

    fn open_raster(path: &Path) -> Result<Self, PhotoError> {
        let mut decoder = debug_span!("raster_decoder")
            .in_scope(|| ImageReader::open(path))
            .map_err(|source| PhotoError::Read { path: path.to_owned(), source })?
            .into_decoder()
            .map_err(|source| image_err(path, source))?;
        let has_exif = matches!(decoder.exif_metadata(), Ok(Some(_)));
        let orientation =
            has_exif.then(|| decoder.orientation().ok()).flatten().map(|o| u16::from(o.to_exif()));
        Ok(Self {
            info: PhotoInfo {
                path: path.to_owned(),
                kind: PhotoKind::Raster,
                metadata: MerleMetaData { orientation, ..Default::default() },
            },
            source: Source::Raster(Box::new(decoder)),
        })
    }

    fn open_raw(path: &Path) -> Result<Self, PhotoError> {
        let loader = raw_loader();
        let source = debug_span!("raw_source")
            .in_scope(|| rawler::rawsource::RawSource::new_lazy(path))
            .map_err(|source| PhotoError::Read { path: path.to_owned(), source })?;

        let decoder = debug_span!("get_decoder").in_scope(|| loader.get_decoder(&source)).map_err(
            |source| PhotoError::Decode { path: path.to_owned(), source: Box::new(source) },
        )?;
        let raw_metadata =
            decoder.raw_metadata(&source, &rawler::decoders::RawDecodeParams::default()).map_err(
                |source| PhotoError::Metadata { path: path.to_owned(), source: Box::new(source) },
            )?;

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
            info: PhotoInfo { path: path.to_owned(), kind: PhotoKind::Raw, metadata },
            source: Source::Raw { source, decoder },
        })
    }
}

impl Source {
    fn preview(self, path: &Path) -> Result<Preview, PhotoError> {
        let image = match self {
            Self::Raster(decoder) => debug_span!("raster_decode")
                .in_scope(|| DynamicImage::from_decoder(decoder))
                .map_err(|source| image_err(path, source))?,
            // Since rawler 0.9, CR3's `preview_image` is the medium PRVW JPEG
            // and the full-size one moved to `full_image`; prefer that where a
            // decoder has it.
            Self::Raw { source, decoder } => debug_span!("preview_image")
                .in_scope(|| {
                    let params = rawler::decoders::RawDecodeParams::default();
                    match decoder.full_image(&source, &params)? {
                        Some(image) => Ok(Some(image)),
                        None => decoder.preview_image(&source, &params),
                    }
                })
                .map_err(|source| PhotoError::Preview {
                    path: path.to_owned(),
                    source: Box::new(source),
                })?
                .ok_or_else(|| PhotoError::NoPreview { path: path.to_owned() })?,
        };
        Ok(Preview { image })
    }
}

fn image_err(path: &Path, source: image::ImageError) -> PhotoError {
    PhotoError::Image { path: path.to_owned(), source: Box::new(source) }
}
