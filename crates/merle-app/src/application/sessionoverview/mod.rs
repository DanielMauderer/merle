use std::path::PathBuf;

use iced::{
    Element, Task, Theme,
    widget::{column, row, rule},
};

use crate::application::sessionoverview::{
    content::{Content, ContentMessage, NewSessionInfo}, header::{Header, HeaderMessage}, sidebar::{Sidebar, SidebarMessage},
};

pub(crate) mod content;
pub(crate) mod header;
pub(crate) mod sidebar;

#[derive(Debug, Clone)]
pub(crate) enum SessionOverviewMessage {
    Header(HeaderMessage),
    Sidebar(SidebarMessage),
    Content(ContentMessage),
}

#[derive(Debug, Default)]
pub(crate) struct SessionOverview {
    sidebar: Sidebar,
    filter: Header,
    content: Content,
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
            SessionOverviewMessage::Header(m) => Action::ChangeTheme(self.filter.update(m)),
            SessionOverviewMessage::Sidebar(_) => Action::None,
            SessionOverviewMessage::Content(m) => match self.content.update(m) {
                content::Action::None => Action::None,
                content::Action::Run(task) => {
                    Action::Run(task.map(SessionOverviewMessage::Content))
                }
                content::Action::StartSession(dir) => Action::StartSession(dir),
            },
        }
    }

    pub(crate) fn view(&self) -> Element<'_, SessionOverviewMessage> {
        let filter = Element::from(self.filter.view()).map(SessionOverviewMessage::Header);
        let sidebar = Element::from(self.sidebar.view()).map(SessionOverviewMessage::Sidebar);
        let content = Element::from(self.content.view()).map(SessionOverviewMessage::Content);

        column![filter, rule::horizontal(1), row![sidebar, rule::vertical(1), content]].into()
    }
}
