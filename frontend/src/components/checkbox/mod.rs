//! A checkbox with its label. Enter and Space toggle it when it has keyboard focus.

use iced::widget::checkbox as iced_checkbox;
use iced::widget::checkbox::{Status, Style};
use iced::{Background, Border, Theme};

use super::{Ctx, Element};
use crate::app::focus;
use crate::theme::color;
use crate::theme::space::{radius_field, Space, BORDER_WIDTH, FOCUS_WIDTH};
use crate::theme::TextStyle;

pub fn checkbox<'a, M: Clone + 'static>(ctx: &Ctx, label: &'a str, checked: bool, on_toggle: impl Fn(bool) -> M + 'a) -> Element<'a, M> {
    let id = focus::register_button(Some(&on_toggle(!checked)));
    let focused = ctx.is_focused(id);
    let scale = ctx.scale;
    iced_checkbox(checked)
        .label(label)
        .on_toggle(on_toggle)
        .size(TextStyle::Body.size(scale))
        .text_size(TextStyle::Body.size(scale))
        .font(TextStyle::Body.font())
        .spacing(Space::S.px(scale))
        .style(move |_: &Theme, status: Status| {
            let checked = matches!(status, Status::Active { is_checked: true } | Status::Hovered { is_checked: true } | Status::Disabled { is_checked: true });
            Style {
                background: Background::Color(if checked { color::EMERALD } else { color::WHITE }),
                icon_color: color::WHITE,
                border: Border {
                    color: if focused { color::GOLD } else { color::CONTROL_BORDER },
                    width: if focused { FOCUS_WIDTH } else { BORDER_WIDTH },
                    radius: (radius_field(scale) / 2.0).into(),
                },
                text_color: Some(color::TEXT),
            }
        })
        .into()
}
