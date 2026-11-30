//! An on/off switch with its label (and optional description).

use iced::widget::toggler::{Status, Style};
use iced::widget::{column, toggler};
use iced::{Background, Color, Theme};

use super::{Ctx, Element};
use crate::app::focus;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, TextStyle};

pub fn switch<'a, M: Clone + 'static>(ctx: &Ctx, label: &'a str, description: Option<&'a str>, on: bool, on_toggle: impl Fn(bool) -> M + 'a) -> Element<'a, M> {
    let id = focus::register_button(Some(&on_toggle(!on)));
    let focused = ctx.is_focused(id);
    let t = toggler(on)
        .label(label)
        .on_toggle(on_toggle)
        .size(TextStyle::Body.size(ctx.scale) * 1.5)
        .text_size(TextStyle::Body.size(ctx.scale))
        .font(TextStyle::Body.font())
        .spacing(Space::S.px(ctx.scale))
        .style(move |_: &Theme, status: Status| {
            let is_on = matches!(status, Status::Active { is_toggled: true } | Status::Hovered { is_toggled: true } | Status::Disabled { is_toggled: true });
            Style {
                background: Background::Color(if is_on { color::EMERALD } else { color::CONTROL_BORDER }),
                background_border_width: if focused { crate::theme::space::FOCUS_WIDTH } else { 0.0 },
                background_border_color: if focused { color::GOLD } else { Color::TRANSPARENT },
                foreground: Background::Color(color::WHITE),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: Some(color::TEXT),
                border_radius: None,
                padding_ratio: 0.2,
            }
        });
    match description {
        Some(d) => column![t, styled(d, TextStyle::Small, ctx.scale).color(color::TEXT_MUTED)].spacing(Space::XS.px(ctx.scale)).into(),
        None => t.into(),
    }
}
