use std::fmt::Debug;

use iced::{Element, Subscription, Task, Theme};
use tracing::debug;

use crate::application::{
    action::Action,
    image_detail::{self, ImageDetail, ImageDetailMessage},
    image_overview::{self, ImageOverview, ImageOverviewMessage},
    session::Session,
    session_overview::{self, SessionOverview, SessionOverviewMessage},
};

#[derive(Debug, Default)]
pub(crate) struct Application {
    theme: Option<Theme>,
    screen: Screen,
}

#[derive(Debug)]
enum Screen {
    SessionOverview(SessionOverview),
    Culling(Culling),
}

impl Default for Screen {
    fn default() -> Self {
        Screen::SessionOverview(SessionOverview::default())
    }
}

#[derive(Debug)]
struct Culling {
    session: Session,
    overview: ImageOverview,
    detail: Option<ImageDetail>,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    SessionOverview(SessionOverviewMessage),
    ImageOverview(ImageOverviewMessage),
    ImageDetail(ImageDetailMessage),
}

impl Application {
    pub(crate) fn title(&self) -> String {
        match &self.screen {
            Screen::SessionOverview(_) => "Merle".to_owned(),
            Screen::Culling(culling) => format!(
                "Merle - {}",
                culling.session.origin_dir().file_name().unwrap_or_default().display()
            ),
        }
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SessionOverview(message) => {
                let Screen::SessionOverview(page) = &mut self.screen else {
                    return dropped(&message);
                };
                match page.update(message) {
                    Action::None => Task::none(),
                    Action::Run(task) => task.map(Message::SessionOverview),
                    Action::Navigate(session_overview::Navigation::ChangeTheme(theme)) => {
                        self.theme = Some(theme);
                        Task::none()
                    }
                    Action::Navigate(session_overview::Navigation::StartSession(info)) => {
                        self.screen = Screen::Culling(Culling {
                            session: Session::new(info),
                            overview: ImageOverview::default(),
                            detail: None,
                        });
                        Task::none()
                    }
                }
            }
            Message::ImageOverview(message) => {
                let Screen::Culling(culling) = &mut self.screen else {
                    return dropped(&message);
                };
                match culling.overview.update(&mut culling.session, message) {
                    Action::None => Task::none(),
                    Action::Run(task) => task.map(Message::ImageOverview),
                    Action::Navigate(image_overview::Navigation::OpenDetail) => {
                        culling.detail = Some(ImageDetail::default());
                        Task::none()
                    }
                    Action::Navigate(image_overview::Navigation::EndSession) => {
                        self.screen = Screen::default();
                        Task::none()
                    }
                }
            }
            Message::ImageDetail(message) => {
                let Screen::Culling(culling) = &mut self.screen else {
                    return dropped(&message);
                };
                let Some(detail) = &mut culling.detail else {
                    return dropped(&message);
                };
                match detail.update(&mut culling.session, message) {
                    Action::None => Task::none(),
                    Action::Run(task) => task.map(Message::ImageDetail),
                    Action::Navigate(image_detail::Navigation::Back) => {
                        culling.detail = None;
                        Task::none()
                    }
                }
            }
        }
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        match &self.screen {
            Screen::SessionOverview(page) => {
                page.view(self.theme.as_ref()).map(Message::SessionOverview)
            }
            Screen::Culling(Culling { session, overview, detail }) => match detail {
                Some(detail) => detail.view(session).map(Message::ImageDetail),
                None => overview.view(session).map(Message::ImageOverview),
            },
        }
    }

    /// Only the visible page subscribes: while the detail is open, the
    /// overview's key bindings are off.
    pub(crate) fn subscription(&self) -> Subscription<Message> {
        match &self.screen {
            Screen::SessionOverview(page) => page.subscription().map(Message::SessionOverview),
            Screen::Culling(Culling { overview, detail, .. }) => match detail {
                Some(detail) => detail.subscription().map(Message::ImageDetail),
                None => overview.subscription().map(Message::ImageOverview),
            },
        }
    }

    pub(crate) fn theme(&self) -> Option<Theme> {
        self.theme.clone()
    }
}

fn dropped(message: &impl Debug) -> Task<Message> {
    debug!(?message, "dropped message for an inactive screen");
    Task::none()
}
