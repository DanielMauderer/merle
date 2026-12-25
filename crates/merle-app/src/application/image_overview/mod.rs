use std::path::PathBuf;

use iced::{
    Element,
    widget::{button, column, rule, text},
};

use crate::application::sessionoverview::content::NewSessionInfo;

#[derive(Debug, Clone)]
pub(crate) enum ImageOverviewMessage {
    Back,
}

pub(crate) enum Action {
    Back,
}

#[derive(Debug)]
pub(crate) struct ImageOverview {
    origin_dir: PathBuf,
    destination_dir: PathBuf,
    max_burst_offset: f32,
}

impl ImageOverview {
    pub(crate) fn new(dir: NewSessionInfo) -> Self {
        Self {
            origin_dir: dir.origin_dir,
            destination_dir: dir.destination_dir,
            max_burst_offset: dir.max_burst_offset,
        }
    }

    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_value,
        reason = "stub; keeps the same update shape as the other pages"
    )]
    pub(crate) fn update(&mut self, message: ImageOverviewMessage) -> Action {
        match message {
            ImageOverviewMessage::Back => Action::Back,
        }
    }

    pub(crate) fn view(&self) -> Element<'_, ImageOverviewMessage> {
        column![
            text(self.origin_dir.display().to_string()),
            text(self.destination_dir.display().to_string()),
            text(self.max_burst_offset.to_string()),
            rule::horizontal(1),
            button("Back").on_press(ImageOverviewMessage::Back)
        ]
        .into()
    }
}
