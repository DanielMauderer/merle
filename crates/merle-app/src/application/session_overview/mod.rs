use iced::{
    Element, Task, Theme,
    widget::{column, row, rule},
};

use crate::application::session_overview::{
    creation_form::{CreationForm, CreationFormMessage, NewSessionInfo},
    header::{Header, HeaderMessage},
    session_history::{SessionHistory, SessionHistoryMessage},
};

pub(crate) mod creation_form;
pub(crate) mod header;
pub(crate) mod session_history;

#[derive(Debug, Clone)]
pub(crate) enum SessionOverviewMessage {
    Header(HeaderMessage),
    SessionHistory(SessionHistoryMessage),
    CreationForm(CreationFormMessage),
}

#[derive(Debug, Default)]
pub(crate) struct SessionOverview {
    session_history: SessionHistory,
    header: Header,
    creation_form: CreationForm,
}

pub(crate) enum Action {
    None,
    Run(Task<SessionOverviewMessage>),
    StartSession(NewSessionInfo),
    ChangeTheme(Theme),
}

impl SessionOverview {
    pub(crate) fn update(&mut self, message: SessionOverviewMessage) -> Action {
        match message {
            SessionOverviewMessage::Header(message) => {
                Action::ChangeTheme(self.header.update(message))
            }
            SessionOverviewMessage::SessionHistory(_) => Action::None,
            SessionOverviewMessage::CreationForm(message) => {
                match self.creation_form.update(message) {
                    creation_form::Action::None => Action::None,
                    creation_form::Action::Run(task) => {
                        Action::Run(task.map(SessionOverviewMessage::CreationForm))
                    }
                    creation_form::Action::StartSession(session_info) => {
                        Action::StartSession(session_info)
                    }
                }
            }
        }
    }

    pub(crate) fn view(&self) -> Element<'_, SessionOverviewMessage> {
        let header = Element::from(self.header.view()).map(SessionOverviewMessage::Header);
        let session_history =
            Element::from(self.session_history.view()).map(SessionOverviewMessage::SessionHistory);
        let creation_form =
            Element::from(self.creation_form.view()).map(SessionOverviewMessage::CreationForm);

        column![
            header,
            rule::horizontal(1),
            row![session_history, rule::vertical(1), creation_form]
        ]
        .into()
    }
}
