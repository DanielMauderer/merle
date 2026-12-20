use std::path::PathBuf;

use iced::{
    Element, Task, border,
    widget::{center, column, container, row},
};

use crate::application::{
    content::{Content, ContentMessage},
    filter::{Filter, FilterMessage},
    sidebar::{Sidebar, SidebarMessage},
};

#[derive(Debug, Default)]
pub(crate) struct Application {
    title: &'static str,
    dir: Option<PathBuf>,
    sidebar: Sidebar,
    filter: Filter,
    content: Content,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Filter(FilterMessage),
    Sidebar(SidebarMessage),
    Content(ContentMessage),
    Picked(Option<PathBuf>),
}

impl Application {
    pub(crate) fn title(&self) -> String {
        format!("{} - Layout - Iced", self.title)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Filter(m) => match m {
                FilterMessage::OpenFolder => Task::perform(
                    async {
                        rfd::AsyncFileDialog::new().pick_folder().await.map(|h| h.path().to_owned())
                    },
                    Message::Picked,
                ),
            },
            Message::Sidebar(m) => match m {},
            Message::Content(m) => match m {},
            Message::Picked(Some(path)) => {
                self.dir = Some(path.clone());
                self.content.set_dir(path);
                Task::none()
            }
            Message::Picked(None) => Task::none(), // cancelled
        }
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        let filter = Element::from(self.filter.view()).map(Message::Filter);
        let sidebar = Element::from(self.sidebar.view()).map(Message::Sidebar);
        let content = Element::from(self.content.view()).map(Message::Content);

        center(column![filter, row!(sidebar, content)])
            .style(|theme| {
                let palette = theme.extended_palette();

                container::Style::default()
                    .border(border::color(palette.background.strong.color).width(4))
            })
            .padding(4)
            .into()
    }
}
