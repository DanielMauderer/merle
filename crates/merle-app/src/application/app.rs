use iced::{Element, Task, Theme};

use crate::application::{
    image_overview::{ImageOverview, ImageOverviewMessage},
    sessionoverview::{
        SessionOverview, SessionOverviewMessage, content::ContentMessage, header::HeaderMessage,
    },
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

pub(crate) enum NavigateRequest {
    Session,
    Overview,
}

impl Application {
    pub(crate) fn title(&self) -> String {
        format!("{} - Layout - Iced", self.title)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SessionOverview(m) => match &m {
                SessionOverviewMessage::Header(h) => match h {
                    HeaderMessage::ThemeSelected(theme) => {
                        self.theme = Some(theme.to_owned());
                        Task::none()
                    }
                },
                SessionOverviewMessage::Sidebar(_m) => Task::none(),
                SessionOverviewMessage::Content(c) => {
                    if let ContentMessage::StartSession = c {
                        self.navigate(&NavigateRequest::Overview);
                    }

                    if let AppPage::SessionOverview(current_page) = &mut self.page {
                        return current_page.update(m).map(Message::SessionOverview);
                    }
                    Task::none()
                }
            },
            Message::ImageOverview(m) => match &m {
                ImageOverviewMessage::Back => {
                    self.navigate(&NavigateRequest::Session);
                    Task::none()
                }
            },
        }
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        match &self.page {
            AppPage::SessionOverview(p) => Element::from(p.view()).map(Message::SessionOverview),
            AppPage::ImageOverview(p) => Element::from(p.view()).map(Message::ImageOverview),
        }
    }

    pub(crate) fn theme(&self) -> Option<Theme> {
        self.theme.clone()
    }

    pub(crate) fn navigate(&mut self, destination: &NavigateRequest) {
        match &destination {
            NavigateRequest::Overview => {
                self.page = AppPage::ImageOverview(ImageOverview::default());
            }
            NavigateRequest::Session => {
                self.page = AppPage::SessionOverview(SessionOverview::default());
            }
        }
    }
}
