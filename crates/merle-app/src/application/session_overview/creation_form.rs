use std::path::PathBuf;

use iced::{
    Alignment::End,
    Center, Fill, Task,
    widget::{Container, button, column, container, radio, row, slider, space, text},
};

#[derive(Debug)]
pub(crate) struct CreationForm {
    origin_dir: Option<PathBuf>,
    destination_choice: Option<DestinationChoice>,
    destination_dir: Option<PathBuf>,
    max_burst_offset: f32,
}

impl Default for CreationForm {
    fn default() -> Self {
        Self {
            destination_choice: Some(DestinationChoice::InPlace),
            origin_dir: Option::default(),
            destination_dir: Option::default(),
            max_burst_offset: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DestinationChoice {
    InPlace,
    CustomPath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FolderTarget {
    Origin,
    Destination,
}

#[derive(Debug, Clone)]
pub(crate) enum CreationFormMessage {
    OpenFolder(FolderTarget),
    FolderPicked(FolderTarget, Option<PathBuf>),
    StartSession,
    DestinationChoiceSelected(DestinationChoice),
    MaxBurstOffsetChanged(f32),
}

pub(crate) enum Action {
    None,
    Run(Task<CreationFormMessage>),
    StartSession(NewSessionInfo),
}

pub(crate) struct NewSessionInfo {
    pub(crate) origin_dir: PathBuf,
    pub(crate) destination_dir: PathBuf,
    pub(crate) max_burst_offset: f32,
}

impl CreationForm {
    fn folder_mut(&mut self, target: FolderTarget) -> &mut Option<PathBuf> {
        match target {
            FolderTarget::Origin => &mut self.origin_dir,
            FolderTarget::Destination => &mut self.destination_dir,
        }
    }

    pub(crate) fn update(&mut self, message: CreationFormMessage) -> Action {
        match message {
            CreationFormMessage::OpenFolder(target) => Action::Run(Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .pick_folder()
                        .await
                        .map(|handle| handle.path().to_owned())
                },
                move |path| CreationFormMessage::FolderPicked(target, path),
            )),
            CreationFormMessage::FolderPicked(target, Some(path)) => {
                *self.folder_mut(target) = Some(path);
                Action::None
            }
            CreationFormMessage::FolderPicked(_, None) => Action::None,
            CreationFormMessage::StartSession => {
                match (&self.origin_dir, &self.destination_choice, &self.destination_dir) {
                    (Some(origin_dir), Some(DestinationChoice::InPlace), _) => {
                        Action::StartSession(NewSessionInfo {
                            origin_dir: origin_dir.clone(),
                            destination_dir: origin_dir.clone(),
                            max_burst_offset: self.max_burst_offset,
                        })
                    }
                    (
                        Some(origin_dir),
                        Some(DestinationChoice::CustomPath),
                        Some(destination_dir),
                    ) => Action::StartSession(NewSessionInfo {
                        origin_dir: origin_dir.clone(),
                        destination_dir: destination_dir.clone(),
                        max_burst_offset: self.max_burst_offset,
                    }),
                    _ => Action::None,
                }
            }
            CreationFormMessage::DestinationChoiceSelected(choice) => {
                self.destination_choice = Some(choice);
                Action::None
            }
            CreationFormMessage::MaxBurstOffsetChanged(value) => {
                self.max_burst_offset = value;
                Action::None
            }
        }
    }

    pub(crate) fn view(&self) -> Container<'_, CreationFormMessage> {
        let origin_path =
            if let Some(path) = &self.origin_dir { path.to_str().unwrap_or("") } else { "" };

        let destination_path =
            if let Some(path) = &self.destination_dir { path.to_str().unwrap_or("") } else { "" };

        let source = column![
            "Source",
            row![
                origin_path,
                button("pick working folder")
                    .on_press(CreationFormMessage::OpenFolder(FolderTarget::Origin))
            ]
        ];

        let in_place = radio(
            "In Place",
            DestinationChoice::InPlace,
            self.destination_choice,
            CreationFormMessage::DestinationChoiceSelected,
        );
        let custom_path = radio(
            "Custom path",
            DestinationChoice::CustomPath,
            self.destination_choice,
            CreationFormMessage::DestinationChoiceSelected,
        );

        let destination = if let Some(DestinationChoice::CustomPath) = self.destination_choice {
            column![
                "Destination",
                in_place,
                custom_path,
                row![
                    destination_path,
                    button("pick destination folder")
                        .on_press(CreationFormMessage::OpenFolder(FolderTarget::Destination))
                ]
            ]
        } else {
            column!["Destination", in_place, custom_path,]
        };
        let burst = column![
            "Burst options",
            row![
                text(self.max_burst_offset.to_string()),
                slider(
                    0.0..=2.0,
                    self.max_burst_offset,
                    CreationFormMessage::MaxBurstOffsetChanged
                )
                .step(0.1f32)
            ]
        ];

        let footer = if self.origin_dir.is_some()
            && (self.destination_choice == Some(DestinationChoice::InPlace)
                || (self.destination_choice == Some(DestinationChoice::CustomPath)
                    && self.destination_dir.is_some()))
            && self.max_burst_offset >= 0.0f32
        {
            row![
                space::horizontal(),
                button("Start Culling").on_press(CreationFormMessage::StartSession)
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
