use std::fmt::{self, Write as _};

use glyphon::{
    Buffer, Cache, Family, FontSystem, Resolution, Shaping, SwashCache, TextArea, TextAtlas,
    TextRenderer, Viewport,
};
use merle_photo::MerleMetaData;
use tracing::info;
use wgpu::TextureFormat;
use winit::window::Window;

use crate::error::GpuError;
use crate::gpu::Gpu;

pub struct InfoView {
    font_system: FontSystem,
    swash_cache: SwashCache,
    font_viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    text_buffer: Buffer,

    image_metadata: Option<MerleMetaData>,
}

impl fmt::Debug for InfoView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InfoView")
            .field("font_viewport", &self.font_viewport)
            .field("text_buffer", &self.text_buffer)
            .field("image_metadata", &self.image_metadata)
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

        Self {
            font_system,
            swash_cache,
            font_viewport,
            atlas,
            text_renderer,
            text_buffer,
            image_metadata: None,
        }
    }

    pub fn set_metadata(&mut self, metadata: &MerleMetaData) {
        self.image_metadata = Some(metadata.clone());
    }

    pub fn prepare(&mut self, gpu: &Gpu) -> Result<(), GpuError> {
        self.font_viewport
            .update(&gpu.queue, Resolution { width: gpu.config.width, height: gpu.config.height });

        let text = self.metadata_string();
        self.text_buffer.set_text(
            &text,
            &glyphon::Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
            None,
        );
        self.text_buffer.shape_until_scroll(&mut self.font_system, false);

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

    pub fn metadata_string(&self) -> String {
        let mut meta_string = String::new();
        if let Some(meta) = &self.image_metadata {
            info!("{:?}", meta);
            if let Some(iso) = meta.iso_speed {
                let _ = writeln!(meta_string, "iso: {iso}");
            }
            if let Some(shutter) = meta.shutter_speed_value {
                let _ = writeln!(meta_string, "shutter: {shutter}");
            }
            if let Some(exposure) = meta.exposure_time {
                let _ = writeln!(meta_string, "exposure: {exposure}");
            }
            if let Some(f) = meta.fnumber {
                let _ = writeln!(meta_string, "f: {f}");
            }
            if let Some(lense) = &meta.lens_model {
                let _ = writeln!(meta_string, "lense: {lense}");
            }
            if let Some(focal_length) = meta.focal_length {
                let _ = writeln!(meta_string, "focal_length: {focal_length}");
            }
        }
        meta_string
    }
}
