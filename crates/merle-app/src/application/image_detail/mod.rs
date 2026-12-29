use iced::{
    Center, Element, Fill, Subscription,
    widget::{button, column, container, row, rule, space, text},
};

use crate::application::{
    action,
    image_detail::image::{Image, ImageMessage},
    session::Session,
    style,
};

mod image;

#[derive(Debug, Clone)]
pub(crate) enum ImageDetailMessage {
    Back,
    Image(ImageMessage),
}

pub(crate) enum Navigation {
    Back,
}

pub(crate) type Action = action::Action<ImageDetailMessage, Navigation>;

#[derive(Debug, Default)]
pub(crate) struct ImageDetail {
    image: Image,
}

impl ImageDetail {
    #[expect(clippy::unused_self, reason = "stub; image will route its messages through here")]
    pub(crate) fn update(&mut self, _session: &mut Session, message: ImageDetailMessage) -> Action {
        match message {
            ImageDetailMessage::Back => Action::Navigate(Navigation::Back),
            ImageDetailMessage::Image(message) => match message {},
        }
    }

    #[expect(clippy::unused_self, reason = "stub; will hold the detail view's key bindings")]
    pub(crate) fn subscription(&self) -> Subscription<ImageDetailMessage> {
        Subscription::none()
    }

    pub(crate) fn view<'a>(&'a self, session: &'a Session) -> Element<'a, ImageDetailMessage> {
        column![
            header(),
            rule::horizontal(1),
            row![self.image.view().map(ImageDetailMessage::Image), details(session)]
        ]
        .into()
    }
}

fn header<'a>() -> Element<'a, ImageDetailMessage> {
    row!["Image detail", space::horizontal(), button("Back").on_press(ImageDetailMessage::Back)]
        .padding(10)
        .align_y(Center)
        .width(Fill)
        .into()
}

fn details(session: &Session) -> Element<'_, ImageDetailMessage> {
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
