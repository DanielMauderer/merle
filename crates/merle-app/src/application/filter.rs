use iced::{
    Center,
    widget::{Container, container, row, space},
};

#[derive(Debug, Default)]
pub(crate) struct Filter {}

#[derive(Debug, Clone)]
pub(crate) enum FilterMessage {}

impl Filter {
    pub(crate) fn view(&self) -> Container<'_, FilterMessage> {
        container(
            row![space::horizontal(), "Header!", space::horizontal(),].padding(10).align_y(Center),
        )
    }
}
