use iced::widget::container::Style;
use iced::{Background, Gradient, Radians, Theme};

use crate::theme::color;

pub fn sidebar() -> impl Fn(&Theme) -> Style {
    |_| Style {
        text_color: Some(color::TEXT_ON_DARK),
        background: Some(Background::Gradient(Gradient::Linear(
            iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, color::EMERALD).add_stop(1.0, color::EMERALD_DEEP),
        ))),
        ..Style::default()
    }
}
