// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use merle_photo_derive::MetaFields;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rational {
    pub n: u32,
    pub d: u32,
}

impl Rational {
    /// `None` when the denominator is zero.
    #[must_use]
    pub fn as_f32(self) -> Option<f32> {
        #[expect(clippy::cast_precision_loss, reason = "display precision is enough")]
        (self.d != 0).then(|| self.n as f32 / self.d as f32)
    }
}

impl From<rawler::formats::tiff::Rational> for Rational {
    fn from(r: rawler::formats::tiff::Rational) -> Self {
        Self { n: r.n, d: r.d }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SRational {
    pub n: i32,
    pub d: i32,
}

impl SRational {
    /// `None` when the denominator is zero.
    #[must_use]
    pub fn as_f32(self) -> Option<f32> {
        #[expect(clippy::cast_precision_loss, reason = "display precision is enough")]
        (self.d != 0).then(|| self.n as f32 / self.d as f32)
    }
}

impl From<rawler::formats::tiff::SRational> for SRational {
    fn from(r: rawler::formats::tiff::SRational) -> Self {
        Self { n: r.n, d: r.d }
    }
}

#[derive(Debug, Clone, Default, MetaFields)]
pub struct MerleMetaData {
    pub orientation: Option<u16>,
    pub exposure_time: Option<Rational>,
    pub fnumber: Option<f32>,
    pub aperture_value: Option<f32>,
    pub iso_speed_ratings: Option<u16>,
    pub iso_speed: Option<u32>,
    pub exposure_bias: Option<SRational>,
    pub max_aperture_value: Option<f32>,
    pub focal_length: Option<f32>,
    pub lens_make: Option<String>,
    pub lens_model: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_are_unique() {
        for &field in MetaField::ALL {
            assert_eq!(MetaField::from_key(field.key()), Some(field));
        }
        let mut keys: Vec<_> = MetaField::ALL.iter().map(|f| f.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), MetaField::ALL.len());
    }

    #[test]
    fn unknown_key_is_none() {
        assert_eq!(MetaField::from_key("nope"), None);
    }

    #[test]
    fn get_returns_present_fields_only() {
        let meta = MerleMetaData { iso_speed: Some(400), ..Default::default() };
        assert!(matches!(meta.get(MetaField::IsoSpeed), Some(MetaValue::IsoSpeed(&400))));
        assert!(meta.get(MetaField::Fnumber).is_none());
    }
}
