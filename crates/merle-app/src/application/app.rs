use iced::{
    Element, Theme, border,
    widget::{center, column, container, row},
};

use crate::application::{content::Content, filter::Filter, sidebar::Sidebar};

#[derive(Debug)]
pub(crate) struct Application {
    title: &'static str,
    sidebar: Sidebar,
    filter: Filter,
    content: Content,
    theme: Option<Theme>,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {}

impl Application {
    pub(crate) fn new() -> Self {
        Self {
            title: "test",
            sidebar: Sidebar::default(),
            filter: Filter::default(),
            content: Content::default(),
            theme: None,
        }
    }

    pub(crate) fn title(&self) -> String {
        format!("{} - Layout - Iced", self.title)
    }

    pub(crate) fn update(&mut self, message: Message) {}

    pub(crate) fn view(&self) -> Element<'_, Message> {
        let filter = self.filter.view();
        let sidebar = self.sidebar.view();
        let content = self.content.view();

        center(column![filter, row![sidebar, content]])
            .style(|theme| {
                let palette = theme.extended_palette();

                container::Style::default()
                    .border(border::color(palette.background.strong.color).width(4))
            })
            .padding(4)
            .into()
    }

    pub(crate) fn theme(&self) -> Option<Theme> {
        self.theme.clone()
    }
}
