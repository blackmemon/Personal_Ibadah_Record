use iced::widget::button::{Status, Style};
use iced::{Background, Border, Color, Theme};

use super::Variant;
use crate::theme::color::{self, Surface};
use crate::theme::space::{self, BORDER_WIDTH, FOCUS_WIDTH};
use crate::theme::state::{self, Interaction};
use crate::theme::Scale;

fn interaction(status: Status) -> Interaction {
    match status {
        Status::Active => Interaction::Idle,
        Status::Hovered => Interaction::Hovered,
        Status::Pressed => Interaction::Pressed,
        Status::Disabled => Interaction::Disabled,
    }
}

pub fn style(variant: Variant, surface: Surface, scale: Scale, focused: bool) -> impl Fn(&Theme, Status) -> Style {
    move |_, status| {
        let i = interaction(status);
        let radius = space::radius_field(scale);
        let ring = if focused { Some(state::focus_color(surface)) } else { None };
        let border = |c: Color, w: f32| Border { color: ring.unwrap_or(c), width: if ring.is_some() { FOCUS_WIDTH } else { w }, radius: radius.into() };
        let disabled = i == Interaction::Disabled;
        match variant {
            Variant::Primary => {
                let bg = match i {
                    Interaction::Hovered | Interaction::Pressed => color::EMERALD_DEEP,
                    Interaction::Disabled => color::with_alpha(color::EMERALD, 0.55),
                    Interaction::Idle => color::EMERALD,
                };
                Style { background: Some(Background::Color(bg)), text_color: color::TEXT_ON_DARK, border: border(color::EMERALD_DEEP, 0.0), ..Style::default() }
            }
            Variant::Danger => {
                let bg = if disabled { color::with_alpha(color::DANGER, 0.55) } else { color::DANGER };
                Style { background: Some(Background::Color(bg)), text_color: color::WHITE, border: border(color::DANGER, 0.0), ..Style::default() }
            }
            Variant::Secondary => Style {
                background: state::fill(surface, i).or(Some(Background::Color(Color::TRANSPARENT))),
                text_color: if disabled { state::disabled_text(surface) } else { surface.text() },
                border: border(color::CONTROL_BORDER, BORDER_WIDTH),
                ..Style::default()
            },
            Variant::Ghost => Style {
                background: state::fill(surface, i),
                text_color: if disabled { state::disabled_text(surface) } else { surface.text() },
                border: border(Color::TRANSPARENT, 0.0),
                ..Style::default()
            },
            Variant::Tile => Style {
                background: Some(Background::Color(color::with_alpha(color::WHITE, 0.18))),
                text_color: color::TEXT_ON_DARK,
                border: border(color::with_alpha(color::GOLD_SOFT, 0.5), BORDER_WIDTH),
                ..Style::default()
            },
            Variant::Link => Style {
                background: None,
                text_color: if surface.is_dark() { color::GOLD_SOFT } else { color::EMERALD },
                border: border(Color::TRANSPARENT, 0.0),
                ..Style::default()
            },
        }
    }
}
