use std::path::PathBuf;

use iced::{
    Alignment::End,
    Center, Fill, Task,
    widget::{Container, button, column, container, radio, row, slider, space, text},
};

#[derive(Debug, Default)]
pub(crate) struct Content {
    origin_dir: Option<PathBuf>,
    selection: Option<DestinationCoice>,
    destination_dir: Option<PathBuf>,
    max_burst_offset: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DestinationCoice {
    InPlace,
    CustomPath,
}

#[derive(Debug, Clone)]
pub(crate) enum ContentMessage {
    OpenFolder,
    Picked(Option<PathBuf>),
    OpenDestFolder,
    PickedDest(Option<PathBuf>),
    StartSession,
    RadioSelected(DestinationCoice),
    ValueChanged(f32),
}

pub(crate) enum Action {
    None,
    Run(Task<ContentMessage>),
    StartSession(NewSessionInfo),
}

pub(crate) struct NewSessionInfo {
    pub(crate) origin_dir: PathBuf,
    pub(crate) destination_dir: PathBuf,
    pub(crate) max_burst_offset: f32,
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
                self.origin_dir = Some(path);
                Action::None
            }
            ContentMessage::OpenDestFolder => Action::Run(Task::perform(
                async {
                    rfd::AsyncFileDialog::new().pick_folder().await.map(|h| h.path().to_owned())
                },
                ContentMessage::PickedDest,
            )),
            ContentMessage::PickedDest(Some(path)) => {
                self.destination_dir = Some(path);
                Action::None
            }
            ContentMessage::Picked(None) | ContentMessage::PickedDest(None) => Action::None,
            ContentMessage::StartSession => {
                match (&self.origin_dir, &self.selection, &self.destination_dir) {
                    (Some(or_dir), Some(DestinationCoice::InPlace), _) => {
                        Action::StartSession(NewSessionInfo {
                            origin_dir: or_dir.clone(),
                            destination_dir: or_dir.clone(),
                            max_burst_offset: self.max_burst_offset,
                        })
                    }
                    (Some(or_dir), Some(DestinationCoice::CustomPath), Some(dest_dir)) => {
                        Action::StartSession(NewSessionInfo {
                            origin_dir: or_dir.clone(),
                            destination_dir: dest_dir.clone(),
                            max_burst_offset: self.max_burst_offset,
                        })
                    }
                    _ => Action::None,
                }
            }
            ContentMessage::RadioSelected(destination_coice) => {
                self.selection = Some(destination_coice);
                Action::None
            }
            ContentMessage::ValueChanged(value) => {
                self.max_burst_offset = value;
                Action::None
            }
        }
    }

    pub(crate) fn view(&self) -> Container<'_, ContentMessage> {
        let origin_path =
            if let Some(path) = &self.origin_dir { path.to_str().unwrap_or("") } else { "" };

        let destination_path =
            if let Some(path) = &self.destination_dir { path.to_str().unwrap_or("") } else { "" };

        let source = column![
            "Source",
            row![origin_path, button("pick working folder").on_press(ContentMessage::OpenFolder)]
        ];

        let in_place = radio(
            "In Place",
            DestinationCoice::InPlace,
            self.selection,
            ContentMessage::RadioSelected,
        );
        let custom_path = radio(
            "Custom path",
            DestinationCoice::CustomPath,
            self.selection,
            ContentMessage::RadioSelected,
        );

        let destination = if let Some(DestinationCoice::CustomPath) = self.selection {
            column![
                "Destination",
                in_place,
                custom_path,
                row![
                    destination_path,
                    button("pick destination folder").on_press(ContentMessage::OpenDestFolder)
                ]
            ]
        } else {
            column!["Destination", in_place, custom_path,]
        };
        let burst = column![
            "Burst options",
            row![
                text(self.max_burst_offset.to_string()),
                slider(0.0..=2.0, self.max_burst_offset, ContentMessage::ValueChanged).step(0.1f32)
            ]
        ];

        let footer = if self.origin_dir.is_some()
            && (self.selection == Some(DestinationCoice::InPlace)
                || (self.selection == Some(DestinationCoice::CustomPath)
                    && self.destination_dir.is_some()))
            && self.max_burst_offset >= 0.0f32
        {
            row![
                space::horizontal(),
                button("Start Culling").on_press(ContentMessage::StartSession)
            ]
            .align_y(End)
            .width(Fill)
        } else {
            row![space::horizontal(), button("Start Culling")].align_y(End).width(Fill)
        };
        container(
            column![source, destination, burst, space::vertical(), footer]
                .spacing(40)
                .align_x(Center)
                .width(Fill),
        )
        .padding(10)
    }
}
