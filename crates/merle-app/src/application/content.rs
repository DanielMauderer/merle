use std::path::PathBuf;

use iced::{
    Center, Fill,
    widget::{Container, column, container, scrollable},
};

#[derive(Debug, Default)]
pub(crate) struct Content {
    dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub(crate) enum ContentMessage {}

impl Content {
    pub(crate) fn view(&self) -> Container<'_, ContentMessage> {
        let ps = if let Some(path) = &self.dir {
            path.to_str().unwrap_or("")
        } else {
            ""
        };
        container(
            scrollable(column!["Content!", "The end", ps].spacing(40).align_x(Center).width(Fill))
                .height(Fill),
        )
        .padding(10)
    }

    pub(crate) fn set_dir(&mut self, dir: PathBuf) {
        self.dir = Some(dir);
    }
}
