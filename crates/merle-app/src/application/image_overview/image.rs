use iced::{Element, Length::Fill, widget::container};

use crate::application::style;

#[derive(Debug, Default)]
pub(crate) struct Image {}

#[derive(Debug, Clone)]
pub(crate) enum ImageMessage {}

impl Image {
    #[expect(clippy::unused_self, reason = "stub; will own the thumbnail grid state")]
    pub(crate) fn view(&self) -> Element<'_, ImageMessage> {
        container("Image").padding(10).width(Fill).height(Fill).style(style::canvas).into()
    }
}
