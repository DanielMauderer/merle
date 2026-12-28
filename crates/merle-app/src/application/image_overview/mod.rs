use iced::{
    Element,
    widget::{column, row, rule},
};
use tracing::info;

use crate::application::{
    image_overview::{
        details::{Details, DetailsMessage},
        filter::{Filter, FilterMessage},
        header::{Header, HeaderMessage},
        image::{Image, ImageMessage},
    },
    session_overview::creation_form::NewSessionInfo,
};

mod details;
mod filter;
mod header;
mod image;

#[derive(Debug, Clone)]
pub(crate) enum ImageOverviewMessage {
    Header(HeaderMessage),
    Filter(FilterMessage),
    Details(DetailsMessage),
    Image(ImageMessage),
}

pub(crate) enum Action {
    Navigate,
    None,
}

#[derive(Debug, Default)]
pub(crate) struct ImageOverview {
    header: Header,
    filter: Filter,
    details: Details,
    image: Image,
}

impl ImageOverview {
    pub(crate) fn new(session_info: NewSessionInfo) -> Self {
        info!(
            "{} {} {}",
            session_info.origin_dir.display(),
            session_info.destination_dir.display(),
            session_info.max_burst_offset
        );
        Self { ..Default::default() }
    }

    pub(crate) fn update(&mut self, message: ImageOverviewMessage) -> Action {
        match message {
            ImageOverviewMessage::Header(header_message) => {
                match self.header.update(header_message) {
                    header::Action::Navigate => Action::Navigate,
                }
            }
            ImageOverviewMessage::Filter(_)
            | ImageOverviewMessage::Details(_)
            | ImageOverviewMessage::Image(_) => Action::None,
        }
    }

    pub(crate) fn view(&self) -> Element<'_, ImageOverviewMessage> {
        let header = Element::from(self.header.view()).map(ImageOverviewMessage::Header);
        let filter = Element::from(self.filter.view()).map(ImageOverviewMessage::Filter);
        let image = Element::from(self.image.view()).map(ImageOverviewMessage::Image);
        let details = Element::from(self.details.view()).map(ImageOverviewMessage::Details);

        column![header, rule::horizontal(1), row![filter, image, details]].into()
    }
}
