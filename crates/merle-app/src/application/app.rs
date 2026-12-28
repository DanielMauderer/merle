use iced::{Element, Task, Theme};

use crate::application::{
    image_detail::{self, ImageDetailMessage, ImageDetails},
    image_overview::{self, ImageOverview, ImageOverviewMessage},
    session_overview::{self, SessionOverview, SessionOverviewMessage},
};

#[derive(Debug, Default)]
pub(crate) struct Application {
    title: &'static str,
    page: AppPage,
    theme: Option<Theme>,
}

#[derive(Debug)]
pub(crate) enum AppPage {
    SessionOverview(SessionOverview),
    ImageOverview(ImageOverview),
    ImageDetail(ImageDetails),
}

impl Default for AppPage {
    fn default() -> Self {
        AppPage::SessionOverview(SessionOverview::default())
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    SessionOverview(SessionOverviewMessage),
    ImageOverview(ImageOverviewMessage),
    ImageDetail(ImageDetailMessage),
}

impl Application {
    pub(crate) fn title(&self) -> String {
        format!("{} - Layout - Iced", self.title)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match (&mut self.page, message) {
            (AppPage::SessionOverview(page), Message::SessionOverview(message)) => {
                match page.update(message) {
                    session_overview::Action::None => Task::none(),
                    session_overview::Action::Run(task) => task.map(Message::SessionOverview),
                    session_overview::Action::ChangeTheme(theme) => {
                        self.theme = Some(theme);
                        Task::none()
                    }
                    session_overview::Action::StartSession(session_info) => {
                        self.page = AppPage::ImageOverview(ImageOverview::new(session_info));
                        Task::none()
                    }
                }
            }
            (AppPage::ImageOverview(page), Message::ImageOverview(message)) => {
                match page.update(message) {
                    image_overview::Action::Navigate => {
                        self.page = AppPage::ImageDetail(ImageDetails::default());
                        Task::none()
                    }
                    image_overview::Action::None => Task::none(),
                }
            }
            (AppPage::ImageDetail(page), Message::ImageDetail(message)) => {
                match page.update(message) {
                    image_detail::Action::Navigate => {
                        self.page = AppPage::SessionOverview(SessionOverview::default());
                        Task::none()
                    }
                    image_detail::Action::None => Task::none(),
                }
            }
            _ => Task::none(),
        }
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        match &self.page {
            AppPage::SessionOverview(page) => page.view().map(Message::SessionOverview),
            AppPage::ImageOverview(page) => page.view().map(Message::ImageOverview),
            AppPage::ImageDetail(page) => page.view().map(Message::ImageDetail),
        }
    }

    pub(crate) fn theme(&self) -> Option<Theme> {
        self.theme.clone()
    }
}
