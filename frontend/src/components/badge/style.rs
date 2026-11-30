use iced::widget::container::Style;
use iced::{Background, Border, Color, Theme};

use super::Tone;
use crate::theme::color;
use crate::theme::space::{BORDER_WIDTH, RADIUS_PILL};

pub fn colors(tone: Tone) -> (Color, Color, Color) {
    // (background, text, outline)
    match tone {
        Tone::Neutral => (color::CREAM_DEEP, color::TEXT, color::divider()),
        Tone::Success => (color::with_alpha(color::SUCCESS, 0.12), color::SUCCESS, color::with_alpha(color::SUCCESS, 0.35)),
        Tone::Warning => (color::with_alpha(color::GOLD, 0.16), color::WARNING_TEXT, color::with_alpha(color::GOLD, 0.45)),
        Tone::Error => (color::with_alpha(color::DANGER, 0.10), color::DANGER, color::with_alpha(color::DANGER, 0.35)),
        Tone::Info => (color::with_alpha(color::EMERALD, 0.10), color::EMERALD, color::with_alpha(color::EMERALD, 0.30)),
    }
}

pub fn style(tone: Tone) -> impl Fn(&Theme) -> Style {
    move |_| {
        let (bg, text, outline) = colors(tone);
        Style {
            text_color: Some(text),
            background: Some(Background::Color(bg)),
            border: Border { color: outline, width: BORDER_WIDTH, radius: RADIUS_PILL.into() },
            ..Style::default()
        }
    }
}
