use iced::{Element, Task, Theme};

use crate::application::{
    image_overview::{self, ImageOverview, ImageOverviewMessage},
    sessionoverview::{self, SessionOverview, SessionOverviewMessage},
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
}

impl Application {
    pub(crate) fn title(&self) -> String {
        format!("{} - Layout - Iced", self.title)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match (&mut self.page, message) {
            (AppPage::SessionOverview(page), Message::SessionOverview(m)) => match page.update(m) {
                sessionoverview::Action::None => Task::none(),
                sessionoverview::Action::Run(task) => task.map(Message::SessionOverview),
                sessionoverview::Action::ChangeTheme(theme) => {
                    self.theme = Some(theme);
                    Task::none()
                }
                sessionoverview::Action::StartSession(dir) => {
                    self.page = AppPage::ImageOverview(ImageOverview::new(dir));
                    Task::none()
                }
            },
            (AppPage::ImageOverview(page), Message::ImageOverview(m)) => match page.update(m) {
                image_overview::Action::Back => {
                    self.page = AppPage::SessionOverview(SessionOverview::default());
                    Task::none()
                }
            },
            _ => Task::none(),
        }
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        match &self.page {
            AppPage::SessionOverview(p) => p.view().map(Message::SessionOverview),
            AppPage::ImageOverview(p) => p.view().map(Message::ImageOverview),
        }
    }

    pub(crate) fn theme(&self) -> Option<Theme> {
        self.theme.clone()
    }
}
