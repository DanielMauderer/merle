use iced::{
    Center, Fill, widget::{Container, column, container, scrollable},
};

#[derive(Debug, Default)]
pub(crate) struct Content {}

#[derive(Debug, Clone)]
pub(crate) enum ContentMessage {}

impl Content {
    pub(crate) fn view(&self) -> Container<'_, ContentMessage> {
        container(
            scrollable(column!["Content!", "The end"].spacing(40).align_x(Center).width(Fill))
                .height(Fill),
        )
        .padding(10)
    }
}
