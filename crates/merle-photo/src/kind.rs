// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::path::Path;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
