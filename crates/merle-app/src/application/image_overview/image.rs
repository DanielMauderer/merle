use iced::{
    Element,
    Length::Fill,
    widget::{Column, container, text},
};

use crate::application::style;

#[derive(Debug, Default)]
pub(crate) struct Image {}

#[derive(Debug, Clone)]
pub(crate) enum ImageMessage {}

impl Image {
    #[expect(clippy::unused_self, reason = "stub; will own the thumbnail grid state")]
    pub(crate) fn view(
        &self,
        images: Vec<merle_loader::DirectoryEntity>,
    ) -> Element<'_, ImageMessage> {
        let el: Vec<Element<'_, ImageMessage>> =
            images.iter().map(|e| text(e.name.to_string_lossy().into_owned()).into()).collect();
        let c = Column::from_vec(el);
        container(c).padding(10).width(Fill).height(Fill).style(style::canvas).into()
    }
}
