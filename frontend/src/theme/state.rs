//! How every component looks when idle, hovered, pressed, focused, disabled, in error or loading.
//! Components call these helpers; they never invent their own state colours.

use iced::{Background, Color};

use super::color::{self, Surface};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interaction {
    Idle,
    Hovered,
    Pressed,
    Disabled,
}

/// Background for a state, or `None` to keep the component's own.
pub fn fill(surface: Surface, i: Interaction) -> Option<Background> {
    match (i, surface.is_dark()) {
        (Interaction::Hovered, false) => Some(color::CREAM_DEEP.into()),
        (Interaction::Pressed, false) => Some(color::with_alpha(color::EMERALD, 0.14).into()),
        (Interaction::Hovered, true) => Some(Color { a: 0.12, ..color::WHITE }.into()),
        (Interaction::Pressed, true) => Some(Color { a: 0.20, ..color::WHITE }.into()),
        _ => None,
    }
}

pub fn focus_color(surface: Surface) -> Color {
    if surface.is_dark() {
        color::GOLD_SOFT
    } else {
        color::EMERALD
    }
}

pub fn disabled_text(surface: Surface) -> Color {
    surface.muted_text()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_keeps_the_component_background_and_dark_hover_is_translucent_white() {
        assert!(fill(Surface::Light, Interaction::Idle).is_none());
        assert!(fill(Surface::Light, Interaction::Disabled).is_none());
        assert!(matches!(fill(Surface::Dark, Interaction::Hovered), Some(Background::Color(c)) if c.a < 0.2 && c.r == 1.0));
        assert_ne!(focus_color(Surface::Dark), focus_color(Surface::Light));
    }
}
