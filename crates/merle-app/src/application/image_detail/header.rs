use iced::{
    Length::Fill,
    widget::{Container, button, container, row},
};

#[derive(Debug, Default)]
pub(crate) struct Header {}

pub(crate) enum Action {
    Navigate,
}

#[derive(Debug, Clone)]
pub(crate) enum HeaderMessage {
    Navigate,
}

impl Header {
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_value,
        reason = "stub; keeps the same update shape as the other pages"
    )]
    pub(crate) fn update(&mut self, message: HeaderMessage) -> Action {
        match message {
            HeaderMessage::Navigate => Action::Navigate,
        }
    }

    #[expect(clippy::unused_self, reason = "stub; keeps the same update shape as the other pages")]
    pub(crate) fn view(&self) -> Container<'_, HeaderMessage> {
        container(row!["Image detail", button("Start Culling").on_press(HeaderMessage::Navigate)])
            .width(Fill)
    }
}
