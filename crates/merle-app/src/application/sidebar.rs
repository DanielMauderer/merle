use iced::{
    Center,
    widget::{Container, center_y, column, container},
};

#[derive(Debug, Default)]
pub(crate) struct Sidebar {}

#[derive(Debug, Clone)]
pub(crate) enum SidebarMessage {}

impl Sidebar {
    pub(crate) fn view(&self) -> Container<'_, SidebarMessage> {
        center_y(column!["Sidebar!"].spacing(40).padding(10).width(200).align_x(Center))
            .style(container::rounded_box)
    }
}
