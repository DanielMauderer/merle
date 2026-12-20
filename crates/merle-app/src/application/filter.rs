use iced::{
    Center, widget::{Container, button, container, row, space},
};

#[derive(Debug, Default)]
pub(crate) struct Filter {}

#[derive(Debug, Clone)]
pub(crate) enum FilterMessage {
    OpenFolder,
}

impl Filter {
    pub(crate) fn view(&self) -> Container<'_, FilterMessage> {
        container(
            row![space::horizontal(), "Header!", space::horizontal(),button("pick working folder").on_press(FilterMessage::OpenFolder)].padding(10).align_y(Center),
        )
    }
}
