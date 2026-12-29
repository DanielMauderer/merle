use iced::{
    Theme,
    widget::{button, container},
};

pub(crate) fn panel(theme: &Theme) -> container::Style {
    container::background(theme.extended_palette().background.weaker.color)
}

pub(crate) fn canvas(theme: &Theme) -> container::Style {
    container::background(theme.extended_palette().background.weakest.color)
}

pub(crate) fn link_button(theme: &Theme, status: button::Status) -> button::Style {
    let primary = theme.extended_palette().primary;
    let text_color = match status {
        button::Status::Active => primary.base.color,
        button::Status::Hovered | button::Status::Pressed => primary.strong.color,
        button::Status::Disabled => return button::text(theme, status),
    };
    button::Style { text_color, ..button::text(theme, status) }
}
