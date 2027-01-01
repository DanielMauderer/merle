// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use image::{DynamicImage, GenericImageView, RgbaImage};
use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::thread;
use tracing::instrument;

#[derive(Debug, Clone, Default)]
pub struct Preview {
    pub image: DynamicImage,
}

impl Preview {
    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        self.image.dimensions()
    }

    #[must_use]
    #[instrument(skip_all)]
    pub fn into_rgba8(mut self, threads: NonZeroUsize) -> Self {
        if !matches!(self.image, DynamicImage::ImageRgba8(_)) {
            self.image = to_rgba8(&self.image, threads).into();
        }
        self
    }

    #[must_use]
    pub fn rgba8(&self, max_dim: u32, threads: NonZeroUsize) -> Cow<'_, RgbaImage> {
        let (width, height) = self.dimensions();
        let fits = width <= max_dim && height <= max_dim;
        match &self.image {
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
