use crate::error::{Error, GpuError};
use crate::gpu::Gpu;
use crate::image_view::ImageView;
use crate::info_view::InfoView;
use crate::input::Pointer;
use crate::viewport::{RotationDirection, Viewport};
use merle_cull::{Rating, RatingChange, RatingWriter};
use merle_loader::{Command, LoaderError, LoaderHandle};
use merle_photo::MerleImage;
use std::sync::Arc;
use tracing::instrument;

use winit::event::{ElementState, MouseButton, MouseScrollDelta};
use winit::{
    application::ApplicationHandler,
    event::{KeyEvent, WindowEvent},
    event_loop::{ActiveEventLoop, OwnedDisplayHandle},
    keyboard::{Key, KeyCode, PhysicalKey},
    window::Window,
};

#[derive(Debug)]
pub struct State {
    show_info: bool,

    gpu: Gpu,
    image_view: ImageView,
    info_view: InfoView,
    pointer: Pointer,
    viewport: Viewport,

    window: Arc<Window>,
}

impl State {
    #[instrument(name = "State::new", skip_all)]
    pub async fn new(window: Arc<Window>, display: OwnedDisplayHandle) -> Result<Self, GpuError> {
        let gpu = Gpu::new(Arc::clone(&window), display).await?;
        let image_view = ImageView::new(&gpu.device, gpu.format());
        let info_view = InfoView::new(&window, &gpu);
        let size = window.inner_size();

        let mut state = Self {
            show_info: false,

            window,
            gpu,
            image_view,
            info_view,
            pointer: Pointer::default(),
            viewport: Viewport::default(),
        };
        state.resize(size.width, size.height);
        Ok(state)
    }

    pub fn begin_mouse_pan(&mut self) {
        self.pointer.press();
    }

    pub fn end_mouse_pan(&mut self) {
        self.pointer.release();
    }

    pub fn set_image(&mut self, image: &MerleImage) {
        self.image_view.set_image(&self.gpu.device, &self.gpu.queue, image);
        self.info_view.set_image(image);
        self.window.request_redraw();
    }

    pub fn refresh_info(&mut self, image: &MerleImage) {
        self.info_view.set_image(image);
        self.window.request_redraw();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.gpu.resize(width, height);
        self.viewport.resize(width, height);
        self.window.request_redraw();
    }

    pub fn rotate(&mut self, direction: &RotationDirection) {
        self.viewport.rotate(direction);
        self.window.request_redraw();
    }

    pub fn toggle_info(&mut self) {
        self.show_info = !self.show_info;
        self.window.request_redraw();
    }

    pub fn zoom(&mut self, delta: f64) {
        self.viewport.zoom(delta, self.pointer.position());
        self.window.request_redraw();
    }

    pub fn center(&mut self) {
        self.viewport.center();
        self.window.request_redraw();
    }

    pub fn reset(&mut self) {
        self.viewport.reset();
        self.window.request_redraw();
    }

    pub fn render(&mut self) -> Result<(), GpuError> {
        self.image_view.write_uniform(&self.gpu.queue, &self.viewport);
        if self.show_info {
            self.info_view.prepare(&self.gpu)?;
        }
        let mut text_result = Ok(());
        self.gpu.render(|render_pass| {
            self.image_view.draw(render_pass);
            if self.show_info {
                text_result = self.info_view.draw(render_pass);
            }
        })?;
        text_result
    }

    pub fn update_mouse_position(&mut self, pixels: (f64, f64)) {
        if let Some(delta) = self.pointer.moved(pixels) {
            self.viewport.move_pixel(delta);
            self.window.request_redraw();
        }
    }
}

#[derive(Debug)]
pub enum AppEvent {
    Loaded(Result<Arc<MerleImage>, LoaderError>),
    RatingSaved(Arc<MerleImage>),
}

fn rating_change(event: &KeyEvent) -> Option<RatingChange> {
    if event.state != ElementState::Pressed || event.repeat {
        return None;
    }
    let from_code = match event.physical_key {
        PhysicalKey::Code(KeyCode::Digit0 | KeyCode::Numpad0) => Some(Rating::Unrated),
        PhysicalKey::Code(KeyCode::Digit1 | KeyCode::Numpad1) => Some(Rating::One),
        PhysicalKey::Code(KeyCode::Digit2 | KeyCode::Numpad2) => Some(Rating::Two),
        PhysicalKey::Code(KeyCode::Digit3 | KeyCode::Numpad3) => Some(Rating::Three),
        PhysicalKey::Code(KeyCode::Digit4 | KeyCode::Numpad4) => Some(Rating::Four),
        PhysicalKey::Code(KeyCode::Digit5 | KeyCode::Numpad5) => Some(Rating::Five),
        PhysicalKey::Code(KeyCode::KeyD) => Some(Rating::Rejected),
        _ => None,
    };
    if let Some(rating) = from_code {
        return Some(RatingChange::Set(rating));
    }
    match &event.logical_key {
        Key::Character(c) if matches!(c.as_str(), "+" | "=") => Some(RatingChange::Up),
        Key::Character(c) if c.as_str() == "-" => Some(RatingChange::Down),
        _ => None,
    }
}

#[derive(Debug)]
pub struct App {
    state: Option<State>,
    loader: LoaderHandle,
    rating_writer: RatingWriter<MerleImage>,
    pending: Option<Arc<MerleImage>>,
    /// The image on screen, which rating keys apply to.
    current: Option<Arc<MerleImage>>,
    error: Option<Error>,
    prefetch_started: bool,
}

impl App {
    #[must_use]
    pub fn new(loader: LoaderHandle, rating_writer: RatingWriter<MerleImage>) -> Self {
        Self {
            state: None,
            loader,
            rating_writer,
            pending: None,
            current: None,
            error: None,
            prefetch_started: false,
        }
    }

    fn rate(&self, change: RatingChange) {
        if let Some(image) = &self.current {
            self.rating_writer.send(Arc::clone(image), change);
        }
    }

    fn image_loaded(
        &mut self,
        event_loop: &ActiveEventLoop,
        image: Result<Arc<MerleImage>, LoaderError>,
    ) {
        let image = match image {
            Ok(image) => image,
            Err(err) => return self.fail(event_loop, err.into()),
        };
        match &mut self.state {
            Some(state) => {
                state.set_image(&image);
                self.current = Some(image);
                self.first_image_uploaded();
            }
            None => self.pending = Some(image),
        }
    }

    fn rating_saved(&mut self, image: &Arc<MerleImage>) {
        let on_screen = self.current.as_ref().is_some_and(|current| Arc::ptr_eq(current, image));
        if let (true, Some(state)) = (on_screen, &mut self.state) {
            state.refresh_info(image);
        }
    }

    fn first_image_uploaded(&mut self) {
        if !self.prefetch_started {
            self.prefetch_started = true;
            self.loader.send(Command::StartPrefetch);
        }
    }
    pub fn take_error(&mut self) -> Option<Error> {
        self.error.take()
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Error) {
        self.error.get_or_insert(error);
        event_loop.exit();
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let window = match event_loop.create_window(Window::default_attributes()) {
            Ok(window) => Arc::new(window),
            Err(err) => return self.fail(event_loop, err.into()),
        };
        let state = match pollster::block_on(State::new(window, event_loop.owned_display_handle()))
        {
            Ok(state) => state,
            Err(err) => return self.fail(event_loop, err.into()),
        };
        // An image that is already decoded waits for the first redraw, so
        // the window is shown before its texture upload.
        self.state = Some(state);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Loaded(image) => self.image_loaded(event_loop, image),
            AppEvent::RatingSaved(image) => self.rating_saved(&image),
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = &mut self.state else { return };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                if let Err(err) = state.render() {
                    return self.fail(event_loop, err.into());
                }
                // After the first frame is presented; this requests the next.
                if let Some(image) = self.pending.take() {
                    state.set_image(&image);
                    self.current = Some(image);
                    self.first_image_uploaded();
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if let Some(change) = rating_change(&event) =>
            {
                self.rate(change);
            }
            WindowEvent::KeyboardInput {
                event: KeyEvent { physical_key: PhysicalKey::Code(code), state: key_state, .. },
                ..
            } => match (code, key_state.is_pressed()) {
                (KeyCode::KeyQ, true) => event_loop.exit(),
                (KeyCode::KeyR, true) => state.reset(),
                (KeyCode::KeyC, true) => state.center(),
                (KeyCode::KeyZ, true) => state.rotate(&RotationDirection::Left),
                (KeyCode::KeyX, true) => state.rotate(&RotationDirection::Right),
                (KeyCode::KeyI, true) => state.toggle_info(),
                (KeyCode::ArrowRight, true) => self.loader.send(Command::Next),
                (KeyCode::ArrowLeft, true) => self.loader.send(Command::Prev),
                _ => (),
            },
            WindowEvent::MouseWheel { device_id: _, delta, phase: _ } => {
                let change = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(d) => d.y,
                };
                state.zoom(change);
            }
            WindowEvent::MouseInput { device_id: _, state: button_state, button } => {
                if button != MouseButton::Left {
                    return;
                }
                match button_state {
                    ElementState::Pressed => state.begin_mouse_pan(),
                    ElementState::Released => state.end_mouse_pan(),
                }
            }
            WindowEvent::CursorMoved { device_id: _, position } => {
                state.update_mouse_position(position.into());
            }
            _ => {}
        }
    }
}
