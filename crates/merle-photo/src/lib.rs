// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Open a single photo file (RAW via rawler, raster formats via image): embedded
//! preview, orientation, AF points and metadata. One file, synchronous, no
//! caching.

pub use crate::error::PhotoError;
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader, RgbaImage};
use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::thread;
use tracing::{Span, debug_span, field, instrument};

mod error;
mod metadata;

pub use crate::metadata::{MerleMetaData, MetaField, MetaValue, Rational, SRational};

static RAW_LOADER: OnceLock<rawler::RawLoader> = OnceLock::new();

fn raw_loader() -> &'static rawler::RawLoader {
    RAW_LOADER.get_or_init(|| debug_span!("raw_loader_init").in_scope(rawler::RawLoader::new))
}

pub fn warm_up() {
    raw_loader();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhotoKind {
    #[default]
    Raw,
    Raster,
}

impl PhotoKind {
    /// Formats rawler can extract a preview from. rawler knows more (see the
    /// `raw_extensions_match_rawler` test), but has no preview for those.
    const RAW_EXTENSIONS: [&str; 17] = [
        "3fr", "arq", "arw", "cr2", "cr3", "crm", "dng", "fff", "nef", "nrw", "orf", "ori", "pef",
        "raf", "rw2", "rwl", "sti",
    ];
    const RASTER_EXTENSIONS: [&str; 18] = [
        "bmp", "dds", "ff", "ico", "jfif", "jpeg", "jpg", "pam", "pbm", "pgm", "png", "pnm", "ppm",
        "qoi", "tga", "tif", "tiff", "webp",
    ];

    #[must_use]
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?;
        let is = |list: &[&str]| list.iter().any(|e| ext.eq_ignore_ascii_case(e));
        if is(&Self::RAW_EXTENSIONS) {
            Some(Self::Raw)
        } else if is(&Self::RASTER_EXTENSIONS) {
            Some(Self::Raster)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MerleImage {
    pub path: PathBuf,
    pub kind: PhotoKind,
    pub preview_image: DynamicImage,
    pub metadata: MerleMetaData,
}

impl MerleImage {
    #[instrument(skip_all, fields(path = %path.display(), width = field::Empty, height = field::Empty))]
    pub fn open(path: &Path) -> Result<Self, PhotoError> {
        let image = match PhotoKind::from_path(path) {
            Some(PhotoKind::Raw) => Self::open_raw(path)?,
            Some(PhotoKind::Raster) => Self::open_raster(path)?,
            None => return Err(PhotoError::Unsupported { path: path.to_owned() }),
        };
        let (width, height) = image.dimensions();
        Span::current().record("width", width).record("height", height);
        Ok(image)
    }

    fn open_raster(path: &Path) -> Result<Self, PhotoError> {
        let image_err =
            |source| PhotoError::Image { path: path.to_owned(), source: Box::new(source) };
        let mut decoder = debug_span!("raster_decoder")
            .in_scope(|| ImageReader::open(path))
            .map_err(|source| PhotoError::Read { path: path.to_owned(), source })?
            .into_decoder()
            .map_err(image_err)?;
        let has_exif = matches!(decoder.exif_metadata(), Ok(Some(_)));
        let orientation =
            has_exif.then(|| decoder.orientation().ok()).flatten().map(|o| u16::from(o.to_exif()));
        let preview_image = debug_span!("raster_decode")
            .in_scope(|| DynamicImage::from_decoder(decoder))
            .map_err(image_err)?;
        Ok(Self {
            path: path.to_owned(),
            kind: PhotoKind::Raster,
            preview_image,
            metadata: MerleMetaData { orientation, ..Default::default() },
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
        // Since rawler 0.9, CR3's `preview_image` is the medium PRVW JPEG and
        // the full-size one moved to `full_image`; prefer that where a decoder
        // has it.
        let preview_image = debug_span!("preview_image")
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
            .ok_or_else(|| PhotoError::NoPreview { path: path.to_owned() })?;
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
        Ok(Self { path: path.to_owned(), kind: PhotoKind::Raw, preview_image, metadata })
    }

    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        self.preview_image.dimensions()
    }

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
    fn kind_from_extension_ignores_case() {
        for (name, kind) in [
            ("a.CR3", Some(PhotoKind::Raw)),
            ("a.cr2", Some(PhotoKind::Raw)),
            ("a.NEF", Some(PhotoKind::Raw)),
            ("a.dng", Some(PhotoKind::Raw)),
            ("a.3FR", Some(PhotoKind::Raw)),
            ("a.X3F", None),
            ("a.srw", None),
            ("a.jpg", Some(PhotoKind::Raster)),
            ("a.JPEG", Some(PhotoKind::Raster)),
            ("a.png", Some(PhotoKind::Raster)),
            ("a.TIF", Some(PhotoKind::Raster)),
            ("a.webp", Some(PhotoKind::Raster)),
            ("a.avif", None),
            ("a.HEIC", None),
            ("a.hif", None),
            ("a.hdr", None),
            ("a.EXR", None),
            ("a.gif", None),
            ("a.apng", None),
            ("a.jpg.xmp", None),
            ("jpg", None),
        ] {
            assert_eq!(PhotoKind::from_path(Path::new(name)), kind, "{name}");
        }
    }

    /// Extensions rawler decodes but cannot extract a preview from: the file
    /// has none (ari, Panasonic raw), or rawler's decoder does not implement
    /// `preview_image`. gpr (`GoPro`, DNG-based, new in rawler 0.9) and srw
    /// (preview support new in rawler 0.9) stay here until a CC0 sample
    /// confirms their previews.
    const NO_PREVIEW_EXTENSIONS: [&str; 15] = [
        "ari", "crw", "dcr", "dcs", "erf", "gpr", "iiq", "kdc", "mef", "mos", "mrw", "qtk", "raw",
        "srw", "x3f",
    ];

    /// Every rawler extension is either supported or deliberately left out,
    /// so a format rawler adds or drops fails here.
    #[test]
    fn raw_extensions_match_rawler() {
        let mut ours: Vec<String> = PhotoKind::RAW_EXTENSIONS
            .iter()
            .chain(&NO_PREVIEW_EXTENSIONS)
            .map(|e| e.to_ascii_lowercase())
            .collect();
        let mut theirs: Vec<String> = rawler::decoders::supported_extensions()
            .iter()
            .map(|e| e.to_ascii_lowercase())
            .collect();
        ours.sort();
        theirs.sort();
        assert_eq!(ours, theirs);
    }

    #[test]
    fn opens_jpeg_without_exif() {
        let path = write_jpeg("plain.jpg", None);
        let image = MerleImage::open(&path).expect("open jpeg");
        assert_eq!(image.kind, PhotoKind::Raster);
        assert_eq!(image.dimensions(), (6, 4));
        assert_eq!(image.metadata.orientation, None);
    }

    #[test]
    fn jpeg_orientation_comes_from_exif() {
        let path = write_jpeg("portrait.JPEG", Some(exif_orientation(6)));
        let image = MerleImage::open(&path).expect("open jpeg");
        assert_eq!(image.metadata.orientation, Some(6));
    }

    #[test]
    fn unsupported_extension_is_rejected_before_reading() {
        let err =
            MerleImage::open(Path::new("/does/not/exist.avif")).expect_err("avif must be rejected");
        assert!(matches!(err, PhotoError::Unsupported { .. }), "{err:?}");
    }
}
