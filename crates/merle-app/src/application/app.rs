use iced::{
    Element, Task, Theme,
    widget::{column, row, rule},
};

use crate::application::{
    content::{Content, ContentMessage},
    header::{Header, HeaderMessage},
    sidebar::{Sidebar, SidebarMessage},
};

#[derive(Debug, Default)]
pub(crate) struct Application {
    title: &'static str,
    sidebar: Sidebar,
    filter: Header,
    content: Content,
    theme: Option<Theme>,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Header(HeaderMessage),
    Sidebar(SidebarMessage),
    Content(ContentMessage),
}

impl Application {
    pub(crate) fn title(&self) -> String {
        format!("{} - Layout - Iced", self.title)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Header(m) => match m {
                HeaderMessage::ThemeSelected(theme) => {
                    self.theme = Some(theme);
                    Task::none()
                }
            },
            Message::Sidebar(m) => match m {
                _ => Task::none(),
            },
            Message::Content(m) => self.content.update(m).map(Message::Content),
        }
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        let filter = Element::from(self.filter.view()).map(Message::Header);
        let sidebar = Element::from(self.sidebar.view()).map(Message::Sidebar);
        let content = Element::from(self.content.view()).map(Message::Content);

        column![filter, rule::horizontal(1), row![sidebar, rule::vertical(1), content]].into()
    }

    pub(crate) fn theme(&self) -> Option<Theme> {
        self.theme.clone()
    }
}
