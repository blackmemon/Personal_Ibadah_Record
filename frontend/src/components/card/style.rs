use iced::widget::container::Style;
use iced::{Background, Gradient, Radians, Theme};

use crate::theme::color::{self, Surface};
use crate::theme::space;
use crate::theme::Scale;

pub fn card(scale: Scale, surface: Surface) -> impl Fn(&Theme) -> Style {
    move |_| Style {
        text_color: Some(surface.text()),
        background: Some(Background::Color(match surface {
            Surface::Light => color::WHITE,
            Surface::Subtle => color::CREAM,
            Surface::Dark => color::EMERALD,
        })),
        border: space::card_border(scale),
        shadow: space::card_shadow(),
        ..Style::default()
    }
}

/// The emerald hero panel.
pub fn hero(scale: Scale) -> impl Fn(&Theme) -> Style {
    move |_| Style {
        text_color: Some(color::TEXT_ON_DARK),
        background: Some(Background::Gradient(Gradient::Linear(
            iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_4)).add_stop(0.0, color::EMERALD).add_stop(1.0, color::EMERALD_DEEP),
        ))),
        border: iced::Border { color: color::with_alpha(color::GOLD_SOFT, 0.25), width: space::BORDER_WIDTH, radius: space::radius_card(scale).into() },
        shadow: space::card_shadow(),
        ..Style::default()
    }
}

pub fn page() -> impl Fn(&Theme) -> Style {
    |_| Style {
        text_color: Some(color::TEXT),
        background: Some(Background::Gradient(Gradient::Linear(
            iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, color::PAGE_TOP).add_stop(1.0, color::CREAM),
        ))),
        ..Style::default()
    }
}

pub fn sunken(scale: Scale) -> impl Fn(&Theme) -> Style {
    move |_| Style {
        background: Some(Background::Color(color::CREAM)),
        border: iced::Border { color: color::divider(), width: space::BORDER_WIDTH, radius: space::radius_field(scale).into() },
        ..Style::default()
    }
}
