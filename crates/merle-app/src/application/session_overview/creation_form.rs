use std::{
    error::Error,
    fmt::Write as _,
    iter,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use iced::{
    Alignment::End,
    Center, Color, Element, Fill, Task, task,
    widget::{
        Text, button, center, column, container, opaque, radio, row, slider, space, stack, text,
    },
};
use merle_loader::LoaderError;

use crate::{
    application::{
        action,
        session::{NewSessionInfo, Session},
    },
    widget::Spinner,
};

const MAX_BURST_OFFSET_SECS: f32 = 2.0;

#[derive(Debug, Default)]
pub(crate) struct CreationForm {
    origin_dir: Option<PathBuf>,
    destination_choice: DestinationChoice,
    destination_dir: Option<PathBuf>,
    max_burst_offset: Duration,
    folder_dialog: Option<task::Handle>,
    /// A session is being prepared (images copied); shows the loading popover.
    preparing: bool,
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
    PrepareSession,
    StartSession(Arc<Result<Session, LoaderError>>),
    DestinationChoiceSelected(DestinationChoice),
    MaxBurstOffsetChanged(f32),
}

pub(crate) enum Navigation {
    StartSession(Session),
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
            CreationFormMessage::PrepareSession
            | CreationFormMessage::DestinationChoiceSelected(_)
                if self.folder_dialog.is_some() =>
            {
                Action::None
            }
            CreationFormMessage::PrepareSession => {
                let info = self.session_info();
                let (task, handle) = Task::perform(
                    async {
                        if let Some(info) = info {
                            return Session::create(info).await;
                        }
                        Err(LoaderError::Unknown)
                    },
                    |session| CreationFormMessage::StartSession(Arc::new(session)),
                )
                .abortable();
                self.folder_dialog = Some(handle.abort_on_drop());
                self.preparing = true;
                Action::Run(task)
            }
            CreationFormMessage::StartSession(result) => {
                self.folder_dialog = None;
                self.preparing = false;
                match Arc::try_unwrap(result) {
                    Ok(Ok(session)) => Action::Navigate(Navigation::StartSession(session)),
                    Ok(Err(err)) => {
                        Action::ErrorDialog(error_report("Error loading the directory", &err))
                    }
                    Err(_shared) => {
                        Action::ErrorDialog("Session result was already consumed".to_string())
                    }
                }
            }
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
                    .map(|_| CreationFormMessage::PrepareSession)
            )
        ]
        .align_y(End)
        .width(Fill);

        let form = container(
            column![source, destination, burst, space::vertical(), footer]
                .spacing(40)
                .align_x(Center)
                .width(Fill),
        )
        .padding(10);

        if self.preparing { loading_overlay(form.into()) } else { form.into() }
    }
}

/// Dims `base`, blocks input to it, and shows a spinner in a centered box,
/// styled like the error dialog. Not dismissable: it goes away when the
/// session result arrives.
fn loading_overlay(base: Element<'_, CreationFormMessage>) -> Element<'_, CreationFormMessage> {
    let dialog = container(
        column![Spinner::new(48.0), text("Preparing session…")].spacing(16).align_x(Center),
    )
    .padding(20)
    .style(container::rounded_box);

    let backdrop = center(dialog).style(|_theme| container::Style {
        background: Some(Color { a: 0.6, ..Color::BLACK }.into()),
        ..container::Style::default()
    });

    stack![base, opaque(backdrop)].into()
}

fn path_text<'a>(path: Option<&Path>) -> Text<'a> {
    text(path.map_or_else(String::new, |path| path.display().to_string()))
}

/// `context: err`, then one `caused by:` line per error in its source chain.
fn error_report(context: &str, err: &dyn Error) -> String {
    let mut report = format!("{context}: {err}");
    for cause in iter::successors(err.source(), |&cause| cause.source()) {
        let _ = write!(report, "\ncaused by: {cause}");
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(form: &mut CreationForm, target: FolderTarget, path: &str) {
        let _ = form.update(CreationFormMessage::FolderPicked(target, Some(PathBuf::from(path))));
    }

    /// Whether `PrepareSession` kicks off the (async, filesystem-touching)
    /// session task. The session itself can't be observed in a unit test.
    fn prepare_starts_task(form: &mut CreationForm) -> bool {
        matches!(form.update(CreationFormMessage::PrepareSession), Action::Run(_))
    }

    #[test]
    fn needs_an_origin() {
        assert_eq!(CreationForm::default().session_info(), None);
    }

    #[test]
    fn in_place_uses_origin_as_destination() {
        let mut form = CreationForm::default();
        pick(&mut form, FolderTarget::Origin, "/shoot");
        let _ = form.update(CreationFormMessage::MaxBurstOffsetChanged(0.5));

        assert_eq!(
            form.session_info(),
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
        assert_eq!(form.session_info(), None);

        pick(&mut form, FolderTarget::Destination, "/keepers");
        assert_eq!(form.session_info().map(|info| info.destination_dir), Some("/keepers".into()));
    }

    #[test]
    fn switching_to_in_place_ignores_the_custom_destination() {
        let mut form = CreationForm::default();
        pick(&mut form, FolderTarget::Origin, "/shoot");
        pick(&mut form, FolderTarget::Destination, "/keepers");
        let _ =
            form.update(CreationFormMessage::DestinationChoiceSelected(DestinationChoice::InPlace));
        assert_eq!(form.session_info().map(|info| info.destination_dir), Some("/shoot".into()));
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
        assert!(!prepare_starts_task(&mut form));

        let _ = form.update(CreationFormMessage::FolderPicked(FolderTarget::Destination, None));
        assert!(prepare_starts_task(&mut form));
    }

    #[test]
    fn error_report_lists_each_cause() {
        let err = LoaderError::Copy {
            from: "a".into(),
            to: "b".into(),
            source: std::io::Error::other("disk full"),
        };

        assert_eq!(
            error_report("Error loading the directory", &err),
            "Error loading the directory: cannot copy a to b\ncaused by: disk full"
        );
    }
}
