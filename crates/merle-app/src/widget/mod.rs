use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Widget};
use iced::mouse;
use iced::widget::container::draw_background;
use iced::{Border, Color, Element, Event, Length, Rectangle, Size, Theme};
use image::DynamicImage;

mod spinner;

pub(crate) use spinner::Spinner;

#[derive(Debug, Default)]
pub struct ImageThumpnail<Message> {
    size: f32,
    image: Option<DynamicImage>,
    name: String,
    on_press: Option<Message>,
}

impl<Message> ImageThumpnail<Message>
where
    Message: Default,
{
    pub fn new(size: f32, name: String) -> Self {
        Self { size, name, ..Default::default() }
    }

    pub fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }
}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for ImageThumpnail<Message>
where
    Message: Clone,
    Renderer: renderer::Renderer,
{
    // 1. Wie groß möchte das Widget sein?
    fn size(&self) -> Size<Length> {
        Size { width: Length::Fixed(self.size), height: Length::Fixed(self.size) }
    }

    // 2. Berechnung der exakten Grenzen (Layout-Node)
    fn layout(
        &mut self,
        _tree: &mut widget::Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(
            Length::Fixed(self.size),
            Length::Fixed(self.size),
            Size::ZERO,
        ))
    }

    // 3. Zeichnen des Widgets
    fn draw(
        &self,
        _tree: &widget::Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        renderer.fill_quad(
            renderer::Quad {
                bounds: layout.bounds(),
                border: Border { ..Border::default() },
                ..renderer::Quad::default()
            },
            Color::BLACK,
        );
    }

    // 4. Optional: Auf Events (Mausklicks, Tastatur) reagieren
    fn update(
        &mut self,
        _tree: &mut widget::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Some(on_press) = &self.on_press else { return };
        let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else { return };
        if cursor.is_over(layout.bounds()) {
            // Nachricht an die Hauptanwendung senden
            shell.publish(on_press.clone());
        }
    }

    // 5. Optional: Mauszeiger ändern, wenn man darüber fährt
    fn mouse_interaction(
        &self,
        _tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

// Damit dein Widget nahtlos in `column![]` oder `row![]` genutzt werden kann:
impl<'a, Message, Renderer> From<ImageThumpnail<Message>> for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(circle: ImageThumpnail<Message>) -> Self {
        Self::new(circle)
    }
}
