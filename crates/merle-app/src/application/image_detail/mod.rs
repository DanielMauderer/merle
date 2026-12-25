use iced::{
    Element,
    widget::{column, row, rule},
};

use crate::application::image_detail::{
    details::{Details, DetailsMessage},
    header::{Header, HeaderMessage},
    image::{Image, ImageMessage},
};

mod details;
mod header;
mod image;

#[derive(Debug, Clone)]
pub(crate) enum ImageDetailMessage {
    Header(HeaderMessage),
    Details(DetailsMessage),
    Image(ImageMessage),
}

pub(crate) enum Action {
    Navigate,
    None,
}

#[derive(Debug, Default)]
pub(crate) struct ImageDetails {
    header: Header,
    details: Details,
    image: Image,
}

impl ImageDetails {
    pub(crate) fn update(&mut self, message: ImageDetailMessage) -> Action {
        match message {
            ImageDetailMessage::Header(header_message) => {
                match self.header.update(header_message) {
                    header::Action::Navigate => Action::Navigate,
                }
            }
            ImageDetailMessage::Details(_) | ImageDetailMessage::Image(_) => Action::None,
        }
    }

    pub(crate) fn view(&self) -> Element<'_, ImageDetailMessage> {
        let header = Element::from(self.header.view()).map(ImageDetailMessage::Header);
        let image = Element::from(self.image.view()).map(ImageDetailMessage::Image);
        let details = Element::from(self.details.view()).map(ImageDetailMessage::Details);

        column![header, rule::horizontal(1), row![image, details]].into()
    }
}
