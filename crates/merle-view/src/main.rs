// merle — Copyright (C) 2026 Daniel Mauderer
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU General Public License as published by the Free
// Software Foundation, either version 3 of the License, or (at your option)
// any later version. See the LICENSE-GPL file for the full text.

//! Minimal image viewer.
use merle_loader::{LoaderHandle, MerleImageLoader};
use std::env;
use std::ffi::OsStr;
use std::iter;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::format::FmtSpan;
use tracing_subscriber::fmt::time::Uptime;
use winit::event_loop::{ControlFlow, EventLoop};

use crate::app::AppEvent;
use crate::error::Error;
use merle_cull::SidecarStore;

pub mod app;
pub mod error;
pub mod gpu;
pub mod image_view;
pub mod info_view;
pub mod input;
pub mod viewport;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("merle_view=debug,merle_photo=debug,merle_loader=debug,warn")
    });

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_span_events(FmtSpan::CLOSE)
        .with_timer(Uptime::default())
        .with_writer(std::io::stderr)
        .init();
}

fn main() -> ExitCode {
    init_tracing();
    if let Err(err) =
        thread::Builder::new().name("merle-warm-up".into()).spawn(merle_photo::warm_up)
    {
        warn!(%err, "warm-up thread failed to start, the first decode does it");
    }
    match start_app() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let chain: Vec<_> =
                iter::successors(Some(&err as &dyn std::error::Error), |e| e.source())
                    .map(ToString::to_string)
                    .collect();
            error!("{}", chain.join(": "));
            ExitCode::FAILURE
        }
    }
}

fn start_app() -> Result<(), Error> {
    let mut args = env::args_os().skip(1);
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err(Error::Usage);
    };
    let mut dir = PathBuf::from(path);
    let Some(name) = dir.file_name().map(OsStr::to_os_string) else {
        return Err(Error::NoFileName(dir));
    };
    dir.pop();
    if dir.as_os_str().is_empty() {
        dir.push(".");
    }

    let event_loop = EventLoop::<AppEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let loader_proxy = proxy.clone();

    let loader = MerleImageLoader::new_start_image(6, &dir, &name, move |image| {
        let _ = loader_proxy.send_event(AppEvent::Loaded(image));
    })?;

    let sidecars = SidecarStore::spawn(move |update| {
        let _ = proxy.send_event(AppEvent::SidecarUpdated(update));
    })
    .map_err(Error::SidecarStore)?;
    let mut app = app::App::new(LoaderHandle::spawn(loader)?, sidecars);
    info!("entering event loop");
    event_loop.run_app(&mut app)?;
    app.take_error().map_or(Ok(()), Err)
}
