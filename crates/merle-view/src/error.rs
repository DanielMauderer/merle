use merle_loader::LoaderError;
use std::error::Error as StdError;
use std::fmt;
use std::path::PathBuf;
use winit::error::{EventLoopError, OsError};

#[derive(Debug)]
pub enum Error {
    Usage,
    NoFileName(PathBuf),
    EventLoop(EventLoopError),
    CreateWindow(OsError),
    Gpu(GpuError),
    Loader(LoaderError),
    SidecarStore(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage => f.write_str("usage: merle-view <image path>"),
            Self::NoFileName(path) => write!(f, "{} does not name an image file", path.display()),
            Self::EventLoop(_) => f.write_str("event loop failed"),
            Self::CreateWindow(_) => f.write_str("cannot create window"),
            Self::Gpu(err) => err.fmt(f),
            Self::Loader(err) => err.fmt(f),
            Self::SidecarStore(_) => f.write_str("cannot start the sidecar store thread"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Usage | Self::NoFileName(_) => None,
            Self::EventLoop(err) => Some(err),
            Self::CreateWindow(err) => Some(err),
            Self::Gpu(err) => err.source(),
            Self::Loader(err) => err.source(),
            Self::SidecarStore(err) => Some(err),
        }
    }
}

impl From<EventLoopError> for Error {
    fn from(err: EventLoopError) -> Self {
        Self::EventLoop(err)
    }
}

impl From<OsError> for Error {
    fn from(err: OsError) -> Self {
        Self::CreateWindow(err)
    }
}

impl From<GpuError> for Error {
    fn from(err: GpuError) -> Self {
        Self::Gpu(err)
    }
}

impl From<LoaderError> for Error {
    fn from(err: LoaderError) -> Self {
        Self::Loader(err)
    }
}

#[derive(Debug)]
pub enum GpuError {
    CreateSurface(wgpu::CreateSurfaceError),
    RequestAdapter(wgpu::RequestAdapterError),
    RequestDevice(wgpu::RequestDeviceError),
    SurfaceLost,
    TextPrepare(glyphon::PrepareError),
    TextRender(glyphon::RenderError),
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateSurface(_) => f.write_str("cannot create surface"),
            Self::RequestAdapter(_) => f.write_str("no suitable GPU adapter"),
            Self::RequestDevice(_) => f.write_str("cannot create device"),
            Self::SurfaceLost => f.write_str("surface lost"),
            Self::TextPrepare(_) => f.write_str("cannot prepare text"),
            Self::TextRender(_) => f.write_str("cannot render text"),
        }
    }
}

impl StdError for GpuError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::CreateSurface(err) => Some(err),
            Self::RequestAdapter(err) => Some(err),
            Self::RequestDevice(err) => Some(err),
            Self::SurfaceLost => None,
            Self::TextPrepare(err) => Some(err),
            Self::TextRender(err) => Some(err),
        }
    }
}

impl From<glyphon::PrepareError> for GpuError {
    fn from(err: glyphon::PrepareError) -> Self {
        Self::TextPrepare(err)
    }
}

impl From<glyphon::RenderError> for GpuError {
    fn from(err: glyphon::RenderError) -> Self {
        Self::TextRender(err)
    }
}

impl From<wgpu::CreateSurfaceError> for GpuError {
    fn from(err: wgpu::CreateSurfaceError) -> Self {
        Self::CreateSurface(err)
    }
}

impl From<wgpu::RequestAdapterError> for GpuError {
    fn from(err: wgpu::RequestAdapterError) -> Self {
        Self::RequestAdapter(err)
    }
}

impl From<wgpu::RequestDeviceError> for GpuError {
    fn from(err: wgpu::RequestDeviceError) -> Self {
        Self::RequestDevice(err)
    }
}
