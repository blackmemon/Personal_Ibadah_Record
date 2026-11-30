//! The one place overlays (dialog, drawer, menu) are drawn: in a top layer over the screen.
//! Building an overlay traps keyboard focus inside it; the app closes it with Escape and returns
//! focus to the control that opened it.

use iced::widget::{container, mouse_area, opaque, stack, Space as Gap};
use iced::{Alignment, Background, Length, Theme};

use crate::app::focus;
use crate::components::Element;
use crate::theme::color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Center,
    /// Side drawer (full height, right edge).
    Right,
    /// A menu under the user chip.
    TopRight,
}

pub struct Overlay<'a, M> {
    placement: Placement,
    content: Element<'a, M>,
    on_dismiss: M,
}

impl<'a, M: Clone + 'static> Overlay<'a, M> {
    /// `build` runs inside a focus trap, so every control it creates is reachable only while the overlay is open.
    pub fn new(placement: Placement, on_dismiss: M, build: impl FnOnce() -> Element<'a, M>) -> Self {
        focus::begin_trap();
        let content = build();
        focus::end_trap();
        Self { placement, content, on_dismiss }
    }
}

impl<'a, M: Clone + 'static> Overlay<'a, M> {
    /// The same overlay for the application's message type.
    pub fn map<N: Clone + 'static>(self, f: impl Fn(M) -> N + Clone + 'static) -> Overlay<'a, N> {
        Overlay { placement: self.placement, content: self.content.map(f.clone()), on_dismiss: f(self.on_dismiss) }
    }
}

pub fn host<'a, M: Clone + 'static>(base: Element<'a, M>, overlay: Option<Overlay<'a, M>>) -> Element<'a, M> {
    let Some(o) = overlay else { return base };
    focus::register_dismiss(&o.on_dismiss);
    let scrim = mouse_area(
        container(Gap::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_: &Theme| iced::widget::container::Style { background: Some(Background::Color(color::scrim())), ..Default::default() }),
    )
    .on_press(o.on_dismiss);
    let (ax, ay) = match o.placement {
        Placement::Center => (Alignment::Center, Alignment::Center),
        Placement::Right => (Alignment::End, Alignment::Start),
        Placement::TopRight => (Alignment::End, Alignment::Start),
    };
    let panel = container(opaque(o.content)).width(Length::Fill).height(Length::Fill).align_x(ax).align_y(ay);
    stack![base, scrim, panel].into()
}
