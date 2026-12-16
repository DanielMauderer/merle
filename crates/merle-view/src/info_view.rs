use std::fmt::{self, Write as _};

use glyphon::{
    Buffer, Cache, Family, FontSystem, Resolution, Shaping, SwashCache, TextArea, TextAtlas,
    TextRenderer, Viewport,
};
use merle_cull::{Rating, SidecarData};
use merle_photo::{MerleImage, MetaField, MetaValue, Rational, SRational};
use wgpu::TextureFormat;
use winit::window::Window;

use crate::error::GpuError;
use crate::gpu::Gpu;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InfoItem {
    FileName,
    Rating,
    Meta(MetaField),
}

/// How the last change to the shown photo's sidecar went. UI state, not
/// sidecar data, so it is passed next to the `SidecarData`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SaveStatus {
    #[default]
    Ok,
    /// The last change lost against a sidecar changed on disk.
    ChangedOnDisk,
}

/// Items shown in the overlay, in display order. Stand-in for the user config
const ITEMS: &[InfoItem] = &[
    InfoItem::FileName,
    InfoItem::Rating,
    InfoItem::Meta(MetaField::IsoSpeed),
    InfoItem::Meta(MetaField::ExposureBias),
    InfoItem::Meta(MetaField::ExposureTime),
    InfoItem::Meta(MetaField::Fnumber),
    InfoItem::Meta(MetaField::LensModel),
    InfoItem::Meta(MetaField::FocalLength),
];

pub struct InfoView {
    font_system: FontSystem,
    swash_cache: SwashCache,
    font_viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    text_buffer: Buffer,
}

impl fmt::Debug for InfoView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InfoView")
            .field("font_viewport", &self.font_viewport)
            .field("text_buffer", &self.text_buffer)
            .finish_non_exhaustive()
    }
}

impl InfoView {
    pub fn new(window: &Window, gpu: &Gpu) -> Self {
        let scale_factor = window.scale_factor();
        let swapchain_format = TextureFormat::Bgra8UnormSrgb;
        let size = window.inner_size();

        let mut font_system = FontSystem::new();
        let swash_cache = SwashCache::new();
        let cache = Cache::new(&gpu.device);
        let font_viewport = Viewport::new(&gpu.device, &cache);
        let mut atlas = TextAtlas::new(&gpu.device, &gpu.queue, &cache, swapchain_format);
        let text_renderer =
            TextRenderer::new(&mut atlas, &gpu.device, wgpu::MultisampleState::default(), None);
        let mut text_buffer = Buffer::new(&mut font_system, glyphon::Metrics::new(30.0, 42.0));

        #[expect(clippy::cast_possible_truncation, reason = "glyphon needs f32 values")]
        let (physical_width, physical_height) = (
            (f64::from(size.width) * scale_factor) as f32,
            (f64::from(size.height) * scale_factor) as f32,
        );

        text_buffer.set_size(Some(physical_width), Some(physical_height));
        text_buffer.set_text(
            "info",
            &glyphon::Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
            None,
        );
        text_buffer.shape_until_scroll(&mut font_system, false);

        Self { font_system, swash_cache, font_viewport, atlas, text_renderer, text_buffer }
    }

    /// `sidecar` is `None` while it is still being read; its lines are
    /// left out until then.
    pub fn set_image(
        &mut self,
        image: &MerleImage,
        sidecar: Option<&SidecarData>,
        status: SaveStatus,
    ) {
        let text = info_string(image, sidecar, status, ITEMS);
        self.text_buffer.set_text(
            &text,
            &glyphon::Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
            None,
        );
        self.text_buffer.shape_until_scroll(&mut self.font_system, false);
    }

    pub fn prepare(&mut self, gpu: &Gpu) -> Result<(), GpuError> {
        self.font_viewport
            .update(&gpu.queue, Resolution { width: gpu.config.width, height: gpu.config.height });

        self.text_renderer.prepare(
            &gpu.device,
            &gpu.queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.font_viewport,
            [TextArea {
                buffer: &self.text_buffer,
                left: 10.0,
                top: 10.0,
                scale: 1.0,
                bounds: glyphon::TextBounds::default(),
                default_color: glyphon::Color::rgb(255, 255, 255),
                custom_glyphs: &[],
            }],
            &mut self.swash_cache,
        )?;

        self.atlas.trim();
        Ok(())
    }

    pub fn draw(&self, render_pass: &mut wgpu::RenderPass<'_>) -> Result<(), GpuError> {
        self.text_renderer.render(&self.atlas, &self.font_viewport, render_pass)?;
        Ok(())
    }
}

fn info_string(
    image: &MerleImage,
    sidecar: Option<&SidecarData>,
    status: SaveStatus,
    items: &[InfoItem],
) -> String {
    let mut out = String::new();
    for (label, value) in items.iter().filter_map(|&item| format_item(image, sidecar, status, item))
    {
        let _ = writeln!(out, "{label}: {value}");
    }
    out
}

fn format_item(
    image: &MerleImage,
    sidecar: Option<&SidecarData>,
    status: SaveStatus,
    item: InfoItem,
) -> Option<(&'static str, String)> {
    match item {
        InfoItem::FileName => {
            image.path.file_name().map(|name| ("file", name.to_string_lossy().into_owned()))
        }
        InfoItem::Rating => {
            let mut text = format_rating(sidecar?.rating);
            if status == SaveStatus::ChangedOnDisk {
                text.push_str(" (changed on disk)");
            }
            Some(("rating", text))
        }
        InfoItem::Meta(field) => image.metadata.as_ref()?.get(field).map(format_value),
    }
}

/// `★★★☆☆`, or `rejected` / `unrated`.
fn format_rating(rating: Rating) -> String {
    match rating {
        Rating::Rejected => "rejected".to_owned(),
        Rating::Unrated => "unrated".to_owned(),
        stars => {
            let n = usize::try_from(i32::from(stars)).unwrap_or(0);
            format!("{}{}", "★".repeat(n), "☆".repeat(5 - n))
        }
    }
}

fn format_value(value: MetaValue<'_>) -> (&'static str, String) {
    match value {
        MetaValue::Orientation(o) => ("orientation", o.to_string()),
        MetaValue::ExposureTime(&t) => ("exposure", format_exposure(t)),
        MetaValue::Fnumber(f) => ("f", f.to_string()),
        MetaValue::ApertureValue(a) => ("aperture (APEX)", a.to_string()),
        MetaValue::IsoSpeedRatings(i) => ("iso", i.to_string()),
        MetaValue::IsoSpeed(i) => ("iso", i.to_string()),
        MetaValue::ExposureBias(&b) => ("exposure comp", format_bias(b)),
        MetaValue::MaxApertureValue(a) => ("max aperture (APEX)", a.to_string()),
        MetaValue::FocalLength(f) => ("focal_length", f.to_string()),
        MetaValue::LensMake(l) => ("lens make", l.clone()),
        MetaValue::LensModel(l) => ("lens", l.clone()),
    }
}

/// `1/250 s` for exact fractions of a second, decimal seconds otherwise.
fn format_exposure(t: Rational) -> String {
    match t {
        Rational { n: 0, .. } | Rational { d: 0, .. } => format!("{}/{}", t.n, t.d),
        Rational { n, d } if n < d && d % n == 0 => format!("1/{} s", d / n),
        _ => t.as_f32().map_or_else(|| format!("{}/{}", t.n, t.d), |s| format!("{s} s")),
    }
}

/// `+1 1/3 EV`, `-2/3 EV`, `0 EV`: signed, reduced, whole stops split off.
fn format_bias(b: SRational) -> String {
    if b.d == 0 {
        return format!("{}/{} EV", b.n, b.d);
    }
    if b.n == 0 {
        return "0 EV".to_owned();
    }
    let sign = if (b.n < 0) == (b.d < 0) { '+' } else { '-' };
    let (n, d) = (b.n.unsigned_abs(), b.d.unsigned_abs());
    let g = gcd(n, d);
    let (n, d) = (n / g, d / g);
    match (n / d, n % d) {
        (whole, 0) => format!("{sign}{whole} EV"),
        (0, rem) => format!("{sign}{rem}/{d} EV"),
        (whole, rem) => format!("{sign}{whole} {rem}/{d} EV"),
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use merle_photo::MerleMetaData;

    #[test]
    fn rating_formats() {
        assert_eq!(format_rating(Rating::Rejected), "rejected");
        assert_eq!(format_rating(Rating::Unrated), "unrated");
        assert_eq!(format_rating(Rating::One), "★☆☆☆☆");
        assert_eq!(format_rating(Rating::Three), "★★★☆☆");
        assert_eq!(format_rating(Rating::Five), "★★★★★");
    }

    #[test]
    fn exposure_formats() {
        assert_eq!(format_exposure(Rational { n: 1, d: 250 }), "1/250 s");
        assert_eq!(format_exposure(Rational { n: 10, d: 2500 }), "1/250 s");
        assert_eq!(format_exposure(Rational { n: 10, d: 30 }), "1/3 s");
        assert_eq!(format_exposure(Rational { n: 30, d: 1 }), "30 s");
        assert_eq!(format_exposure(Rational { n: 5, d: 2 }), "2.5 s");
    }

    #[test]
    fn bias_formats() {
        assert_eq!(format_bias(SRational { n: 0, d: 3 }), "0 EV");
        assert_eq!(format_bias(SRational { n: -2, d: 3 }), "-2/3 EV");
        assert_eq!(format_bias(SRational { n: 4, d: 6 }), "+2/3 EV");
        assert_eq!(format_bias(SRational { n: 4, d: 3 }), "+1 1/3 EV");
        assert_eq!(format_bias(SRational { n: -6, d: 3 }), "-2 EV");
        assert_eq!(format_bias(SRational { n: 1, d: -2 }), "-1/2 EV");
    }

    #[test]
    fn string_follows_item_order_and_skips_missing() {
        let image = MerleImage {
            path: "/shoot/IMG_0001.CR3".into(),
            metadata: Some(MerleMetaData {
                iso_speed: Some(400),
                fnumber: Some(2.8),
                ..Default::default()
            }),
            ..Default::default()
        };
        let s = info_string(
            &image,
            None,
            SaveStatus::Ok,
            &[
                InfoItem::Meta(MetaField::Fnumber),
                InfoItem::FileName,
                InfoItem::Meta(MetaField::LensModel),
                InfoItem::Meta(MetaField::IsoSpeed),
            ],
        );
        assert_eq!(s, "f: 2.8\nfile: IMG_0001.CR3\niso: 400\n");
    }

    #[test]
    fn file_name_shown_without_metadata() {
        let image = MerleImage { path: "/shoot/a.NEF".into(), ..Default::default() };
        let sidecar = SidecarData::default();
        assert_eq!(
            info_string(&image, Some(&sidecar), SaveStatus::Ok, ITEMS),
            "file: a.NEF\nrating: unrated\n"
        );
    }

    #[test]
    fn rating_hidden_until_loaded_and_flags_conflict() {
        let image = MerleImage { path: "/shoot/a.NEF".into(), ..Default::default() };
        let items = &[InfoItem::Rating];
        assert_eq!(info_string(&image, None, SaveStatus::Ok, items), "");
        let sidecar = SidecarData { rating: Rating::Four };
        assert_eq!(
            info_string(&image, Some(&sidecar), SaveStatus::ChangedOnDisk, items),
            "rating: ★★★★☆ (changed on disk)\n"
        );
    }
}
