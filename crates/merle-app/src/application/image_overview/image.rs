use iced::{
    Element,
    Length::Fill,
    widget::{Grid, container, scrollable},
};

use crate::{application::style, widget::ImageThumpnail};

#[derive(Debug, Default)]
pub(crate) struct Image {}

#[derive(Debug, Clone, Default)]
pub(crate) enum ImageMessage {
    #[default]
    None,
}

impl Image {
    #[expect(clippy::unused_self, reason = "stub; will own the thumbnail grid state")]
    pub(crate) fn view<'a>(
        &self,
        images: impl Iterator<Item = &'a merle_loader::DirectoryEntity>,
    ) -> Element<'_, ImageMessage> {
        let el = images
            .map(|e| ImageThumpnail::new(150.0, e.name.to_string_lossy().into_owned()).into());
        let c = Grid::from_iter(el).columns(5).spacing(15);
        container(scrollable(c)).padding(10).width(Fill).height(Fill).style(style::canvas).into()
    }
}
