use iced::{
    Element,
    Length::Fill,
    Theme,
    widget::{container, row},
};

#[derive(Debug, Default)]
pub(crate) struct Image {}

#[derive(Debug, Clone)]
pub(crate) enum ImageMessage {}

impl Image {
    #[expect(
        clippy::unused_self,
        reason = "stub; keeps the same update shape as the other pages"
    )]
    pub(crate) fn view(&self) -> Element<'_, ImageMessage> {
        container(row!["Image"])
            .height(Fill)
            .width(Fill)
            .style(|theme: &Theme| {
                container::background(theme.extended_palette().background.weakest.color)
            })
            .into()
    }
}
