use std::path::PathBuf;

use iced::{
    Element,
    widget::{button, column, rule, text},
};

#[derive(Debug, Clone)]
pub(crate) enum ImageOverviewMessage {
    Back,
}

pub(crate) enum Action {
    Back,
}

#[derive(Debug)]
pub(crate) struct ImageOverview {
    dir: PathBuf,
}

impl ImageOverview {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self { dir }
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
            text(self.dir.display().to_string()),
            rule::horizontal(1),
            button("Back").on_press(ImageOverviewMessage::Back)
        ]
        .into()
    }
}
