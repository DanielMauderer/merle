use iced::{
    Center, Element, Subscription, Theme,
    widget::{column, pick_list, row, rule, space},
};

use crate::application::{
    action,
    session::{NewSessionInfo, Session},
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

pub(crate) enum Navigation {
    ChangeTheme(Theme),
    StartSession(Session),
}

pub(crate) type Action = action::Action<SessionOverviewMessage, Navigation>;

#[derive(Debug, Default)]
pub(crate) struct SessionOverview {
    session_history: SessionHistory,
    creation_form: CreationForm,
}

impl SessionOverview {
    pub(crate) fn update(&mut self, message: SessionOverviewMessage) -> Action {
        match message {
            SessionOverviewMessage::ThemeSelected(theme) => {
                Action::Navigate(Navigation::ChangeTheme(theme))
            }
            SessionOverviewMessage::SessionHistory(message) => {
                match self.session_history.update(message) {
                    action::Action::None => Action::None,
                    action::Action::ErrorDialog(error) => Action::ErrorDialog(error),
                    action::Action::Run(task) => {
                        Action::Run(task.map(SessionOverviewMessage::SessionHistory))
                    }
                    action::Action::Navigate(never) => match never {},
                }
            }
            SessionOverviewMessage::CreationForm(message) => {
                match self.creation_form.update(message) {
                    action::Action::None => Action::None,
                    action::Action::ErrorDialog(error) => Action::ErrorDialog(error),
                    action::Action::Run(task) => {
                        Action::Run(task.map(SessionOverviewMessage::CreationForm))
                    }
                    action::Action::Navigate(creation_form::Navigation::StartSession(session)) => {
                        Action::Navigate(Navigation::StartSession(session))
                    }
                }
            }
        }
    }

    #[expect(clippy::unused_self, reason = "nothing on this page subscribes to anything yet")]
    pub(crate) fn subscription(&self) -> Subscription<SessionOverviewMessage> {
        Subscription::none()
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
