use std::sync::Arc;

use glyphon::{
    Buffer, Cache, Family, FontSystem, Resolution, Shaping, SwashCache, TextArea, TextAtlas,
    TextRenderer, Viewport,
};
use merle_photo::MerleMetaData;
use tracing::info;
use wgpu::TextureFormat;
use winit::window::Window;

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

impl InfoView {
    pub fn new(window: Arc<Window>, gpu: &Gpu) -> Self {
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

        let physical_width = (size.width as f64 * scale_factor) as f32;
        let physical_height = (size.height as f64 * scale_factor) as f32;

        text_buffer.set_size(Some(physical_width), Some(physical_height));
        text_buffer.set_text(
            "Hello world! 👋\nThis is rendered with 🦅 glyphon 🦁\nThe text below should be partially clipped.\na b c d e f g h i j k l m n o p q r s t u v w x y z",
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

    pub fn prepare(&mut self, gpu: &Gpu) {
        self.font_viewport.update(
            &gpu.queue,
            Resolution { width: gpu.config.width, height: gpu.config.height },
        );

        let text = self.metadata_string();
        self.text_buffer.set_text(
            &text,
            &glyphon::Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
            None,
        );
        self.text_buffer.shape_until_scroll(&mut self.font_system, false);

        self.text_renderer
            .prepare(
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
            )
            .unwrap();

        self.atlas.trim();
    }

    pub fn draw(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        self.text_renderer.render(&self.atlas, &self.font_viewport, render_pass);
    }

    pub fn metadata_string(&self) -> String {
        let mut meta_string = String::from("");
        if let Some(meta) = &self.image_metadata {
            info!("{:?}", meta);
            if let Some(iso) = meta.iso_speed {
                meta_string += &format!("iso: {iso}\n");
            }
            if let Some(shutter) = meta.shutter_speed_value {
                meta_string += &format!("shutter: {shutter}\n");
            }
            if let Some(exposure) = meta.exposure_time {
                meta_string += &format!("exposure: {exposure}\n");
            }
            if let Some(f) = meta.fnumber {
                meta_string += &format!("f: {f}\n");
            }
            if let Some(lense) = &meta.lens_model {
                meta_string += &format!("lense: {lense}\n");
            }
            if let Some(focal_length) = meta.focal_length {
                meta_string += &format!("focal_length: {focal_length}\n");
            }
        }
        meta_string
    }
}
