use iced::{
    Center, Element, Task, Theme,
    widget::{column, pick_list, row, rule, space},
};

use crate::application::{
    session::NewSessionInfo,
    session_overview::{
        creation_form::{CreationForm, CreationFormMessage},
        session_history::{SessionHistory, SessionHistoryMessage},
    },
};

mod creation_form;
mod session_history;

#[derive(Debug, Clone)]
pub(crate) enum SessionOverviewMessage {
    ThemeSelected(Theme),
    SessionHistory(SessionHistoryMessage),
    CreationForm(CreationFormMessage),
}

pub(crate) enum Action {
    None,
    Run(Task<SessionOverviewMessage>),
    ChangeTheme(Theme),
    StartSession(NewSessionInfo),
}

#[derive(Debug, Default)]
pub(crate) struct SessionOverview {
    session_history: SessionHistory,
    creation_form: CreationForm,
}

impl SessionOverview {
    pub(crate) fn update(&mut self, message: SessionOverviewMessage) -> Action {
        match message {
            SessionOverviewMessage::ThemeSelected(theme) => Action::ChangeTheme(theme),
            SessionOverviewMessage::SessionHistory(message) => {
                match self.session_history.update(message) {
                    session_history::Action::None => Action::None,
                }
            }
            SessionOverviewMessage::CreationForm(message) => {
                match self.creation_form.update(message) {
                    creation_form::Action::None => Action::None,
                    creation_form::Action::Run(task) => {
                        Action::Run(task.map(SessionOverviewMessage::CreationForm))
                    }
                    creation_form::Action::StartSession(info) => Action::StartSession(info),
                }
            }
        }
    }

    pub(crate) fn view<'a>(
        &'a self,
        theme: Option<&'a Theme>,
    ) -> Element<'a, SessionOverviewMessage> {
        column![
            header(theme),
            rule::horizontal(1),
            row![
                self.session_history.view().map(SessionOverviewMessage::SessionHistory),
                rule::vertical(1),
                self.creation_form.view().map(SessionOverviewMessage::CreationForm),
            ]
        ]
        .into()
    }
}

fn header(theme: Option<&Theme>) -> Element<'_, SessionOverviewMessage> {
    row![
        "Sessions",
        space::horizontal(),
        pick_list(Theme::ALL, theme, SessionOverviewMessage::ThemeSelected).placeholder("Theme"),
    ]
    .padding(10)
    .align_y(Center)
    .into()
}
