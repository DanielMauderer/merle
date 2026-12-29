use iced::{Element, Length::Fill, widget::container};

use crate::application::style;

#[derive(Debug, Default)]
pub(crate) struct Filter {}

#[derive(Debug, Clone)]
pub(crate) enum FilterMessage {}

impl Filter {
    #[expect(clippy::unused_self, reason = "stub; will own the filter criteria")]
    pub(crate) fn view(&self) -> Element<'_, FilterMessage> {
        container("Filter").padding(10).width(300).height(Fill).style(style::panel).into()
    }
}
