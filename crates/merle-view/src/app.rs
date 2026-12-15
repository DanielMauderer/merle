use crate::error::{Error, GpuError};
use crate::gpu::Gpu;
use crate::image_view::ImageView;
use crate::info_view::InfoView;
use crate::input::Pointer;
use crate::viewport::{RotationDirection, Viewport};
use merle_loader::{Command, LoaderError, LoaderHandle};
use merle_photo::{MerleImage, Rating};
use std::sync::{Arc, PoisonError};
use tracing::{instrument, warn};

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
pub struct App {
    state: Option<State>,
    loader: LoaderHandle,
    pending: Option<Arc<MerleImage>>,
    /// The image on screen, which rating keys apply to.
    current: Option<Arc<MerleImage>>,
    error: Option<Error>,
    prefetch_started: bool,
}

impl App {
    #[must_use]
    pub fn new(loader: LoaderHandle) -> Self {
        Self {
            state: None,
            loader,
            pending: None,
            current: None,
            error: None,
            prefetch_started: false,
        }
    }

    fn rate(&mut self, change: impl FnOnce(Rating) -> Rating) {
        let Some(image) = &self.current else { return };
        {
            let mut sidecar = image.sidecar.lock().unwrap_or_else(PoisonError::into_inner);
            let rating = change(sidecar.rating());
            if rating == sidecar.rating() {
                return;
            }
            if let Err(err) = sidecar.set_rating(rating) {
                warn!(error = %err, path = %image.path.display(), ?rating, "cannot save rating");
            }
        }
        if let Some(state) = &mut self.state {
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

impl ApplicationHandler<Result<Arc<MerleImage>, LoaderError>> for App {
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
        self.state = Some(state);
    }

    fn user_event(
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
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent { logical_key: Key::Character(c), state: ElementState::Pressed, .. },
                ..
            } if matches!(c.as_str(), "+" | "-") => match c.as_str() {
                "+" => self.rate(Rating::up),
                _ => self.rate(Rating::down),
            },
            WindowEvent::KeyboardInput {
                event: KeyEvent { physical_key: PhysicalKey::Code(code), state: key_state, .. },
                ..
            } => match (code, key_state.is_pressed()) {
                (KeyCode::KeyQ, true) => event_loop.exit(),
                (KeyCode::Digit0 | KeyCode::Numpad0, true) => self.rate(|_| Rating::Unrated),
                (KeyCode::Digit1 | KeyCode::Numpad1, true) => self.rate(|_| Rating::One),
                (KeyCode::Digit2 | KeyCode::Numpad2, true) => self.rate(|_| Rating::Two),
                (KeyCode::Digit3 | KeyCode::Numpad3, true) => self.rate(|_| Rating::Three),
                (KeyCode::Digit4 | KeyCode::Numpad4, true) => self.rate(|_| Rating::Four),
                (KeyCode::Digit5 | KeyCode::Numpad5, true) => self.rate(|_| Rating::Five),
                (KeyCode::KeyD, true) => self.rate(|_| Rating::Rejected),
                (KeyCode::NumpadAdd, true) => self.rate(Rating::up),
                (KeyCode::NumpadSubtract, true) => self.rate(Rating::down),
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
