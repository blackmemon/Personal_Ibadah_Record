//! Pick one value from a list (mouse and touch). For a handful of choices prefer `tabs` or the
//! `choice` row, which are fully keyboard reachable.

use iced::widget::pick_list;
use iced::widget::pick_list::{Status, Style};
use iced::{Background, Border, Length, Theme};

use super::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::{pad_xy, radius_field, Space, BORDER_WIDTH, FOCUS_WIDTH};
use crate::theme::TextStyle;

pub fn select<'a, T, M>(ctx: &Ctx, options: Vec<T>, selected: Option<T>, on_select: impl Fn(T) -> M + 'a) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    let scale = ctx.scale;
    pick_list(options, selected, on_select)
        .text_size(TextStyle::Body.size(scale))
        .font(TextStyle::Body.font())
        .padding(pad_xy(Space::M, Space::S, scale))
        .width(Length::Fill)
        .style(move |_: &Theme, status: Status| {
            let open = matches!(status, Status::Opened { .. } | Status::Hovered);
            Style {
                text_color: color::TEXT,
                placeholder_color: color::TEXT_MUTED,
                handle_color: color::EMERALD,
                background: Background::Color(color::WHITE),
                border: Border {
                    color: if open { color::EMERALD } else { color::CONTROL_BORDER },
                    width: if open { FOCUS_WIDTH } else { BORDER_WIDTH },
                    radius: radius_field(scale).into(),
                },
            }
        })
        .into()
}
