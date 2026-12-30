use iced::{
    Center, Element, Fill, Subscription,
    widget::{button, column, container, row, rule, space, text},
};

use crate::application::{
    action,
    image_overview::{
        filter::{Filter, FilterMessage},
        image::{Image, ImageMessage},
    },
    session::Session,
    style,
};

mod filter;
mod image;

#[derive(Debug, Clone)]
pub(crate) enum ImageOverviewMessage {
    OpenDetail,
    EndSession,
    Filter(FilterMessage),
    Image(ImageMessage),
}

pub(crate) enum Navigation {
    OpenDetail,
    EndSession,
}

pub(crate) type Action = action::Action<ImageOverviewMessage, Navigation>;

#[derive(Debug, Default)]
pub(crate) struct ImageOverview {
    filter: Filter,
    image: Image,
}

impl ImageOverview {
    #[expect(
        clippy::unused_self,
        reason = "stub; filter and image will route their messages through here"
    )]
    pub(crate) fn update(
        &mut self,
        _session: &mut Session,
        message: ImageOverviewMessage,
    ) -> Action {
        match message {
            ImageOverviewMessage::OpenDetail => Action::Navigate(Navigation::OpenDetail),
            ImageOverviewMessage::EndSession => Action::Navigate(Navigation::EndSession),
            ImageOverviewMessage::Filter(message) => match message {},
            ImageOverviewMessage::Image(message) => match message {},
        }
    }

    #[expect(clippy::unused_self, reason = "stub; will hold the culling key bindings")]
    pub(crate) fn subscription(&self) -> Subscription<ImageOverviewMessage> {
        Subscription::none()
    }

    pub(crate) fn view<'a>(&'a self, session: &'a Session) -> Element<'a, ImageOverviewMessage> {
        column![
            header(),
            rule::horizontal(1),
            row![
                self.filter.view().map(ImageOverviewMessage::Filter),
                self.image
                    .view(
                        &merle_loader::MerleDirectoryLoader::new(session.origin_dir())
                            .entities()
                            .unwrap_or_default()
                    )
                    .map(ImageOverviewMessage::Image),
                details(session),
            ]
        ]
        .into()
    }
}

fn header<'a>() -> Element<'a, ImageOverviewMessage> {
    row![
        "Images",
        space::horizontal(),
        button("End session").on_press(ImageOverviewMessage::EndSession),
        button("Start Culling").on_press(ImageOverviewMessage::OpenDetail),
    ]
    .spacing(10)
    .padding(10)
    .align_y(Center)
    .width(Fill)
    .into()
}

fn details(session: &Session) -> Element<'_, ImageOverviewMessage> {
    container(
        column![
            "Details",
            text(format!("Source: {}", session.origin_dir().display())),
            text(format!("Destination: {}", session.destination_dir().display())),
            text(format!("Max burst offset: {:.1} s", session.max_burst_offset().as_secs_f32())),
        ]
        .spacing(10),
    )
    .padding(10)
    .width(300)
    .height(Fill)
    .style(style::panel)
    .into()
}
