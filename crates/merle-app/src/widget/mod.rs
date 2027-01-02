use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Widget};
use iced::mouse;
use iced::{Border, Color, Element, Event, Length, Rectangle, Size, Theme};
use image::DynamicImage;

mod spinner;

pub(crate) use spinner::Spinner;

#[derive(Debug)]
pub(crate) struct ImageThumbnail<Message> {
    size: f32,
    #[expect(dead_code, reason = "not drawn yet; the stub paints a placeholder")]
    image: Option<DynamicImage>,
    #[expect(dead_code, reason = "not drawn yet; the stub paints a placeholder")]
    name: String,
    on_press: Option<Message>,
}

impl<Message> ImageThumbnail<Message> {
    pub(crate) fn new(size: f32, name: String) -> Self {
        Self { size, image: None, name, on_press: None }
    }

    #[expect(dead_code, reason = "no caller yet; thumbnails are not clickable")]
    pub(crate) fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }
}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for ImageThumbnail<Message>
where
    Message: Clone,
    Renderer: renderer::Renderer,
{
    // 1. How large the widget wants to be
    fn size(&self) -> Size<Length> {
        Size { width: Length::Fixed(self.size), height: Length::Fixed(self.size) }
    }

    // 2. Compute the exact bounds (layout node)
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

    // 3. Draw the widget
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

    // 4. Optional: react to events (mouse clicks, keyboard)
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
            // Send the message to the application
            shell.publish(on_press.clone());
        }
    }

    // 5. Optional: change the cursor on hover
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

// So the widget can be used directly in `column![]` or `row![]`:
impl<'a, Message, Renderer> From<ImageThumbnail<Message>> for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(circle: ImageThumbnail<Message>) -> Self {
        Self::new(circle)
    }
}
