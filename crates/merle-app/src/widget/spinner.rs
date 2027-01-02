//! An indeterminate loading indicator: a ring of dots with a bright "head"
//! that travels around the circle and a fading tail behind it.
//!
//! The widget animates itself: every redraw it advances its clock and asks
//! for the next frame, so the parent needs no subscription or messages.

use std::f32::consts::TAU;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::time::{Duration, Instant};
use iced::{Border, Element, Event, Length, Rectangle, Size, Theme, mouse, window};

const DOTS: usize = 8;
const REVOLUTION: Duration = Duration::from_millis(1000);
const DOT_FRACTION: f32 = 0.2;
const MIN_ALPHA: f32 = 0.15;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Spinner {
    size: f32,
}

impl Spinner {
    pub(crate) fn new(size: f32) -> Self {
        Self { size }
    }
}

#[derive(Debug, Default)]
struct State {
    started: Option<Instant>,
    elapsed: Duration,
}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for Spinner
where
    Renderer: renderer::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size { width: Length::Fixed(self.size), height: Length::Fixed(self.size) }
    }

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

    fn update(
        &mut self,
        tree: &mut widget::Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let state = tree.state.downcast_mut::<State>();
        let started = *state.started.get_or_insert(*now);
        state.elapsed = now.saturating_duration_since(started);
        shell.request_redraw();
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let center = bounds.center();
        let dot = self.size * DOT_FRACTION;
        let ring = (self.size - dot) / 2.0;
        let color = theme.palette().primary;

        // Position of the head in "dots", fractional part dropped.
        let turns = state.elapsed.as_secs_f32() / REVOLUTION.as_secs_f32();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "fract() is in [0, 1) and DOTS is small, so the result is in 0..DOTS"
        )]
        let head = (turns.fract() * DOTS as f32) as usize;

        for i in 0..DOTS {
            // How many steps this dot trails behind the head (0 = head).
            let behind = (head + DOTS - i) % DOTS;
            #[expect(clippy::cast_precision_loss, reason = "values are below DOTS, exact in f32")]
            let alpha = 1.0 - (1.0 - MIN_ALPHA) * behind as f32 / DOTS as f32;
            // Start at 12 o'clock and go clockwise.
            #[expect(clippy::cast_precision_loss, reason = "values are below DOTS, exact in f32")]
            let angle = TAU * i as f32 / DOTS as f32 - TAU / 4.0;

            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: center.x + ring * angle.cos() - dot / 2.0,
                        y: center.y + ring * angle.sin() - dot / 2.0,
                        width: dot,
                        height: dot,
                    },
                    border: Border { radius: (dot / 2.0).into(), ..Border::default() },
                    ..renderer::Quad::default()
                },
                color.scale_alpha(alpha),
            );
        }
    }
}

impl<'a, Message, Renderer> From<Spinner> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(spinner: Spinner) -> Self {
        Self::new(spinner)
    }
}
