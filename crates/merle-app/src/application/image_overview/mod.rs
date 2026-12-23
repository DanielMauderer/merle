use iced::{
    Element,
    widget::{button, column, rule},
};

#[derive(Debug, Clone)]
pub(crate) enum ImageOverviewMessage {
    Back,
}

#[derive(Debug, Default)]
pub(crate) struct ImageOverview {}

impl ImageOverview {
    pub(crate) fn view(&self) -> Element<'_, ImageOverviewMessage> {
        column![
            "asdasd",
            rule::horizontal(1),
            "asdasdasd",
            button("Back").on_press(ImageOverviewMessage::Back)
        ]
        .into()
    }
}
