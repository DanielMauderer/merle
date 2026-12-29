use std::convert::Infallible;

use iced::{
    Center, Element, Fill,
    widget::{Column, button, column, container, row, scrollable, space, text},
};

use crate::application::{action, style};

#[derive(Debug, Default)]
pub(crate) struct SessionHistory {}

#[derive(Debug, Clone)]
pub(crate) enum SessionHistoryMessage {
    ImportSession,
}

pub(crate) type Action = action::Action<SessionHistoryMessage, Infallible>;

impl SessionHistory {
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_value,
        reason = "stub; importing sessions is not implemented yet"
    )]
    pub(crate) fn update(&mut self, message: SessionHistoryMessage) -> Action {
        match message {
            SessionHistoryMessage::ImportSession => Action::None,
        }
    }

    pub(crate) fn view(&self) -> Element<'_, SessionHistoryMessage> {
        let header = row![
            "RECENT SESSIONS",
            space::horizontal(),
            button("import Session")
                .padding(0)
                .style(style::link_button)
                .on_press(SessionHistoryMessage::ImportSession),
        ];
        container(column![header, self.recent_sessions()].spacing(10).padding(10).align_x(Center))
            .width(400)
            .height(Fill)
            .style(style::panel)
            .into()
    }

    #[expect(clippy::unused_self, reason = "stub; will list the recent sessions it owns")]
    fn recent_sessions(&self) -> Element<'_, SessionHistoryMessage> {
        let mut sessions = Column::new();
        for _ in 0..100 {
            sessions = sessions.push(text("asdasd"));
        }
        scrollable(sessions).width(Fill).into()
    }
}
