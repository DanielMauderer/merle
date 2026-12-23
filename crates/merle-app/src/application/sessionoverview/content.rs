use std::path::PathBuf;

use iced::{
    Center, Fill, Task,
    widget::{Container, button, column, container},
};

#[derive(Debug, Default)]
pub(crate) struct Content {
    dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub(crate) enum ContentMessage {
    OpenFolder,
    Picked(Option<PathBuf>),
    StartSession,
}

pub(crate) enum Action {
    None,
    Run(Task<ContentMessage>),
    StartSession(PathBuf),
}

impl Content {
    pub(crate) fn update(&mut self, message: ContentMessage) -> Action {
        match message {
            ContentMessage::OpenFolder => Action::Run(Task::perform(
                async {
                    rfd::AsyncFileDialog::new().pick_folder().await.map(|h| h.path().to_owned())
                },
                ContentMessage::Picked,
            )),
            ContentMessage::Picked(Some(path)) => {
                self.dir = Some(path);
                Action::None
            }
            ContentMessage::Picked(None) => Action::None,
            ContentMessage::StartSession => match &self.dir {
                Some(dir) => Action::StartSession(dir.clone()),
                None => Action::None,
            },
        }
    }

    pub(crate) fn view(&self) -> Container<'_, ContentMessage> {
        let ps = if let Some(path) = &self.dir { path.to_str().unwrap_or("") } else { "" };
        container(
            column![
                "Content!",
                button("pick working folder").on_press(ContentMessage::OpenFolder),
                "The end",
                ps,
                button("Start Culling")
                    .on_press_maybe(self.dir.as_ref().map(|_| ContentMessage::StartSession)),
                "The end",
            ]
            .spacing(40)
            .align_x(Center)
            .width(Fill),
        )
        .padding(10)
    }
}
