use iced::{
    Center, Theme,
    widget::{Container, container, pick_list, row, space},
};

#[derive(Debug, Default)]
pub(crate) struct Header {
    theme: Option<Theme>,
}

#[derive(Debug, Clone)]
pub(crate) enum HeaderMessage {
    ThemeSelected(Theme),
}

impl Header {
    pub(crate) fn update(&mut self, message: HeaderMessage) -> Theme {
        match message {
            HeaderMessage::ThemeSelected(theme) => {
                self.theme = Some(theme.clone());
                theme
            }
        }
    }

    pub(crate) fn view(&self) -> Container<'_, HeaderMessage> {
        container(
            row![
                "Sessions",
                space::horizontal(),
                pick_list(Theme::ALL, self.theme.as_ref(), HeaderMessage::ThemeSelected)
                    .placeholder("Theme"),
            ]
            .padding(10)
            .align_y(Center),
        )
    }
}
