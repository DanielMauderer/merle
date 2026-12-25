use iced::{
    Element,
    Length::Fill,
    Theme,
    widget::{container, row},
};

#[derive(Debug, Default)]
pub(crate) struct Details {}

#[derive(Debug, Clone)]
pub(crate) enum DetailsMessage {}

impl Details {
    #[expect(clippy::unused_self, reason = "stub; keeps the same update shape as the other pages")]
    pub(crate) fn view(&self) -> Element<'_, DetailsMessage> {
        container(row!["Details"])
            .width(300)
            .height(Fill)
            .style(|theme: &Theme| {
                container::background(theme.extended_palette().background.weaker.color)
            })
            .into()
    }
}
