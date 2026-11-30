use iced::widget::text_input::{Status, Style};
use iced::{Background, Border, Theme};

use crate::theme::color;
use crate::theme::space::{self, BORDER_WIDTH, FOCUS_WIDTH};
use crate::theme::Scale;

pub fn style(scale: Scale, error: bool, focused: bool) -> impl Fn(&Theme, Status) -> Style {
    move |_, status| {
        let active = focused || matches!(status, Status::Focused { .. });
        let border = Border {
            color: if error {
                color::DANGER
            } else if active {
                color::EMERALD
            } else {
                color::CONTROL_BORDER
            },
            width: if error || active { FOCUS_WIDTH } else { BORDER_WIDTH },
            radius: space::radius_field(scale).into(),
        };
        Style {
            background: Background::Color(if matches!(status, Status::Disabled) { color::CREAM } else { color::WHITE }),
            border,
            icon: color::TEXT_MUTED,
            placeholder: color::TEXT_MUTED,
            value: color::TEXT,
            selection: color::with_alpha(color::EMERALD, 0.25),
        }
    }
}
