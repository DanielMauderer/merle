use iced::{
    Element, Task,
    widget::{column, row, rule},
};

use crate::application::sessionoverview::{
    content::{Content, ContentMessage},
    header::{Header, HeaderMessage},
    sidebar::{Sidebar, SidebarMessage},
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

impl SessionOverview {
    pub(crate) fn update(
        &mut self,
        message: SessionOverviewMessage,
    ) -> Task<SessionOverviewMessage> {
        match message {
            SessionOverviewMessage::Header(_) | SessionOverviewMessage::Sidebar(_) => Task::none(),
            SessionOverviewMessage::Content(m) => {
                self.content.update(m).map(SessionOverviewMessage::Content)
            }
        }
    }

    pub(crate) fn view(&self) -> Element<'_, SessionOverviewMessage> {
        let filter = Element::from(self.filter.view()).map(SessionOverviewMessage::Header);
        let sidebar = Element::from(self.sidebar.view()).map(SessionOverviewMessage::Sidebar);
        let content = Element::from(self.content.view()).map(SessionOverviewMessage::Content);

        column![filter, rule::horizontal(1), row![sidebar, rule::vertical(1), content]].into()
    }
}
