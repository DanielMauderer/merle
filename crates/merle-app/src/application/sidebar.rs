use iced::{
    Center, Element, Fill, Theme,
    widget::{
        Column, Container, button, center_y, column, container, row, scrollable, space, text,
    },
};

#[derive(Debug, Default)]
pub(crate) struct Sidebar {}

#[derive(Debug, Clone)]
pub(crate) enum SidebarMessage {
    ImportSession,
    OpenSession,
}

impl Sidebar {
    pub(crate) fn view(&self) -> Element<'_, SidebarMessage> {
        let header = row![
            "RECENT SESSIONS",
            space::horizontal(),
            button("import Session")
                .padding(0)
                .style(|theme: &Theme, status| {
                    let primary = theme.extended_palette().primary;
                    let text_color = match status {
                        button::Status::Active => primary.base.color,
                        button::Status::Hovered | button::Status::Pressed => primary.strong.color,
                        button::Status::Disabled => return button::text(theme, status),
                    };
                    button::Style { text_color, ..button::text(theme, status) }
                })
                .on_press(SidebarMessage::ImportSession),
        ];
        container(column![header, self.recent_sessions(),].spacing(10).padding(10).align_x(Center))
            .width(400)
            .height(Fill)
            .style(|theme: &Theme| {
                container::background(theme.extended_palette().background.weakest.color)
            })
            .into()
    }

    fn recent_sessions(&self) -> Element<'_, SidebarMessage> {
        let mut sessions = Column::new();
        for _ in 0..100 {
            sessions = sessions.push(text("asdasd"));
        }
        scrollable(sessions).width(Fill).into()
    }
}

