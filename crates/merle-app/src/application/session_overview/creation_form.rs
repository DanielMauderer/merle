use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use iced::{
    Alignment::End,
    Center, Element, Fill, Task, task,
    widget::{Text, button, column, container, radio, row, slider, space, text},
};

use crate::application::{action, session::NewSessionInfo};

const MAX_BURST_OFFSET_SECS: f32 = 2.0;

#[derive(Debug, Default)]
pub(crate) struct CreationForm {
    origin_dir: Option<PathBuf>,
    destination_choice: DestinationChoice,
    destination_dir: Option<PathBuf>,
    max_burst_offset: Duration,
    folder_dialog: Option<task::Handle>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum DestinationChoice {
    #[default]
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

pub(crate) enum Navigation {
    StartSession(NewSessionInfo),
}

pub(crate) type Action = action::Action<CreationFormMessage, Navigation>;

impl CreationForm {
    fn folder_mut(&mut self, target: FolderTarget) -> &mut Option<PathBuf> {
        match target {
            FolderTarget::Origin => &mut self.origin_dir,
            FolderTarget::Destination => &mut self.destination_dir,
        }
    }

    fn session_info(&self) -> Option<NewSessionInfo> {
        let origin_dir = self.origin_dir.clone()?;
        let destination_dir = match self.destination_choice {
            DestinationChoice::InPlace => origin_dir.clone(),
            DestinationChoice::CustomPath => self.destination_dir.clone()?,
        };
        Some(NewSessionInfo {
            origin_dir,
            destination_dir,
            max_burst_offset: self.max_burst_offset,
        })
    }

    pub(crate) fn update(&mut self, message: CreationFormMessage) -> Action {
        match message {
            CreationFormMessage::OpenFolder(_) if self.folder_dialog.is_some() => Action::None,
            CreationFormMessage::OpenFolder(target) => {
                let (task, handle) = Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .pick_folder()
                            .await
                            .map(|handle| handle.path().to_owned())
                    },
                    move |path| CreationFormMessage::FolderPicked(target, path),
                )
                .abortable();
                self.folder_dialog = Some(handle.abort_on_drop());
                Action::Run(task)
            }
            CreationFormMessage::FolderPicked(target, path) => {
                self.folder_dialog = None;
                if let Some(path) = path {
                    *self.folder_mut(target) = Some(path);
                }
                Action::None
            }
            CreationFormMessage::StartSession
            | CreationFormMessage::DestinationChoiceSelected(_)
                if self.folder_dialog.is_some() =>
            {
                Action::None
            }
            CreationFormMessage::StartSession => self
                .session_info()
                .map_or(Action::None, |info| Action::Navigate(Navigation::StartSession(info))),
            CreationFormMessage::DestinationChoiceSelected(choice) => {
                self.destination_choice = choice;
                Action::None
            }
            CreationFormMessage::MaxBurstOffsetChanged(secs) => {
                self.max_burst_offset = Duration::try_from_secs_f32(secs).unwrap_or_default();
                Action::None
            }
        }
    }

    pub(crate) fn view(&self) -> Element<'_, CreationFormMessage> {
        let pick_folder = |label, target| {
            button(label).on_press_maybe(
                self.folder_dialog.is_none().then_some(CreationFormMessage::OpenFolder(target)),
            )
        };

        let source = column![
            "Source",
            row![
                path_text(self.origin_dir.as_deref()),
                pick_folder("pick working folder", FolderTarget::Origin)
            ]
        ];

        let in_place = radio(
            "In Place",
            DestinationChoice::InPlace,
            Some(self.destination_choice),
            CreationFormMessage::DestinationChoiceSelected,
        );
        let custom_path = radio(
            "Custom path",
            DestinationChoice::CustomPath,
            Some(self.destination_choice),
            CreationFormMessage::DestinationChoiceSelected,
        );

        let destination = match self.destination_choice {
            DestinationChoice::CustomPath => column![
                "Destination",
                in_place,
                custom_path,
                row![
                    path_text(self.destination_dir.as_deref()),
                    pick_folder("pick destination folder", FolderTarget::Destination)
                ]
            ],
            DestinationChoice::InPlace => column!["Destination", in_place, custom_path],
        };

        let burst_secs = self.max_burst_offset.as_secs_f32();
        let burst = column![
            "Burst options",
            row![
                text(format!("{burst_secs:.1} s")),
                slider(
                    0.0..=MAX_BURST_OFFSET_SECS,
                    burst_secs,
                    CreationFormMessage::MaxBurstOffsetChanged
                )
                .step(0.1f32)
            ]
        ];

        let footer = row![
            space::horizontal(),
            button("Start Culling").on_press_maybe(
                self.session_info()
                    .filter(|_| self.folder_dialog.is_none())
                    .map(|_| CreationFormMessage::StartSession)
            )
        ]
        .align_y(End)
        .width(Fill);

        container(
            column![source, destination, burst, space::vertical(), footer]
                .spacing(40)
                .align_x(Center)
                .width(Fill),
        )
        .padding(10)
        .into()
    }
}

fn path_text<'a>(path: Option<&Path>) -> Text<'a> {
    text(path.map_or_else(String::new, |path| path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(form: &mut CreationForm, target: FolderTarget, path: &str) {
        let _ = form.update(CreationFormMessage::FolderPicked(target, Some(PathBuf::from(path))));
    }

    fn start(form: &mut CreationForm) -> Option<NewSessionInfo> {
        match form.update(CreationFormMessage::StartSession) {
            Action::Navigate(Navigation::StartSession(info)) => Some(info),
            Action::None | Action::Run(_) | Action::ErrorDialog(_) => None,
        }
    }

    #[test]
    fn needs_an_origin() {
        assert_eq!(start(&mut CreationForm::default()), None);
    }

    #[test]
    fn in_place_uses_origin_as_destination() {
        let mut form = CreationForm::default();
        pick(&mut form, FolderTarget::Origin, "/shoot");
        let _ = form.update(CreationFormMessage::MaxBurstOffsetChanged(0.5));

        assert_eq!(
            start(&mut form),
            Some(NewSessionInfo {
                origin_dir: "/shoot".into(),
                destination_dir: "/shoot".into(),
                max_burst_offset: Duration::from_millis(500),
            })
        );
    }

    #[test]
    fn custom_path_needs_a_destination() {
        let mut form = CreationForm::default();
        pick(&mut form, FolderTarget::Origin, "/shoot");
        let _ = form
            .update(CreationFormMessage::DestinationChoiceSelected(DestinationChoice::CustomPath));
        assert_eq!(start(&mut form), None);

        pick(&mut form, FolderTarget::Destination, "/keepers");
        assert_eq!(start(&mut form).map(|info| info.destination_dir), Some("/keepers".into()));
    }

    #[test]
    fn switching_to_in_place_ignores_the_custom_destination() {
        let mut form = CreationForm::default();
        pick(&mut form, FolderTarget::Origin, "/shoot");
        pick(&mut form, FolderTarget::Destination, "/keepers");
        let _ =
            form.update(CreationFormMessage::DestinationChoiceSelected(DestinationChoice::InPlace));
        assert_eq!(start(&mut form).map(|info| info.destination_dir), Some("/shoot".into()));
    }

    #[test]
    fn one_folder_dialog_at_a_time() {
        let mut form = CreationForm::default();
        let open = CreationFormMessage::OpenFolder(FolderTarget::Origin);

        assert!(matches!(form.update(open.clone()), Action::Run(_)));
        assert!(matches!(form.update(open.clone()), Action::None));

        let _ = form.update(CreationFormMessage::FolderPicked(FolderTarget::Origin, None));
        assert!(matches!(form.update(open), Action::Run(_)));
    }

    #[test]
    fn open_dialog_blocks_start_and_destination_choice() {
        let mut form = CreationForm::default();
        pick(&mut form, FolderTarget::Origin, "/shoot");
        let _ = form.update(CreationFormMessage::OpenFolder(FolderTarget::Destination));

        let _ = form
            .update(CreationFormMessage::DestinationChoiceSelected(DestinationChoice::CustomPath));
        assert_eq!(form.destination_choice, DestinationChoice::InPlace);
        assert_eq!(start(&mut form), None);

        let _ = form.update(CreationFormMessage::FolderPicked(FolderTarget::Destination, None));
        assert!(start(&mut form).is_some());
    }
}
